use super::{Control, EngineDocument, LayoutDocumentError, Paragraph, RenderNode, RenderNodeType, Table, page_rect};
use crate::{BodyParagraph, PageRange};
use std::ops::Range;
use std::sync::Arc;

/// The most pages a nested caption creation or removal renders and compares.
const MAX_CAPTION_PAGES: u32 = 64;

/// The table at the end of a nested control path below one body paragraph.
fn path_table_mut<'a>(paragraph: &'a mut Paragraph, path: &[(usize, usize, usize)]) -> Option<&'a mut Table> {
    let (&(control, cell, index), rest) = path.split_first()?;
    let Control::Table(table) = paragraph.controls.get_mut(control)? else { return None; };
    if rest.is_empty() {
        return Some(&mut **table);
    }
    path_table_mut(table.cells.get_mut(cell)?.paragraphs.get_mut(index)?, rest)
}

fn path_table<'a>(paragraph: &'a Paragraph, path: &[(usize, usize, usize)]) -> Option<&'a Table> {
    let (&(control, cell, index), rest) = path.split_first()?;
    let Control::Table(table) = paragraph.controls.get(control)? else { return None; };
    if rest.is_empty() {
        return Some(&**table);
    }
    path_table(table.cells.get(cell)?.paragraphs.get(index)?, rest)
}

/// Reports why a nested caption creation or removal stopped, so a test run shows the stage
/// and the engine's own message behind `EditFailed`.
fn report(step: &str, detail: impl std::fmt::Debug) {
    eprintln!("[rhwp-wrap N006] nested caption {step}: {detail:?}");
}

/// The section with every HWPX paragraph ID (`<hp:p id>`) cleared. A standard HWPX save numbers
/// paragraphs in serialization order, so adding or removing a caption paragraph moves every
/// later ID. Only body paragraphs, table cells and table captions are walked. Any other control
/// may hold paragraphs or references to these IDs, so the comparison is refused.
fn without_hwpx_paragraph_ids(mut section: ::rhwp::model::document::Section) -> Option<::rhwp::model::document::Section> {
    fn clear(paragraph: &mut Paragraph) -> Option<()> {
        let header = &mut paragraph.raw_header_extra;
        if header.len() == 10 && header[..6] == [0; 6] {
            header.clear();
        }
        for control in &mut paragraph.controls {
            match control {
                Control::SectionDef(_) | Control::ColumnDef(_) => {}
                Control::Table(table) => {
                    for cell in &mut table.cells {
                        for paragraph in &mut cell.paragraphs { clear(paragraph)?; }
                    }
                    if let Some(caption) = &mut table.caption {
                        for paragraph in &mut caption.paragraphs { clear(paragraph)?; }
                    }
                }
                _ => return None,
            }
        }
        Some(())
    }
    if !section.section_def.master_pages.is_empty() {
        return None;
    }
    for paragraph in &mut section.paragraphs { clear(paragraph)?; }
    Some(section)
}

/// A saved caption keeps the content the live caption had. Its row records and paragraph ID
/// are rebuilt by the save, so they are not compared here.
fn same_caption_content(saved: &::rhwp::model::shape::Caption, live: &::rhwp::model::shape::Caption) -> bool {
    use ::rhwp::model::raw_provenance::record_digest;
    let ([saved_paragraph], [live_paragraph]) = (saved.paragraphs.as_slice(), live.paragraphs.as_slice()) else {
        return false;
    };
    saved.direction == live.direction && saved.spacing == live.spacing && saved.width == live.width
        && saved.max_width == live.max_width && saved.include_margin == live.include_margin
        && record_digest(&saved.vert_align) == record_digest(&live.vert_align)
        && saved_paragraph.text == live_paragraph.text && saved_paragraph.controls.is_empty()
        && saved_paragraph.para_shape_id == live_paragraph.para_shape_id
        && record_digest(&saved_paragraph.char_shapes) == record_digest(&live_paragraph.char_shapes)
}

/// Binds creation to the inspected document and selected nested table.
pub struct NestedVerticalCaptionCreation {
    direction: crate::NestedVerticalCaption,
    identity: Arc<()>,
    address: crate::NestedCellAddress,
    format: crate::DocumentFormat,
    token: String,
}

/// Approval for deleting one existing top caption from the inspected document.
pub struct NestedTopCaptionRemoval {
    direction: crate::NestedVerticalCaption,
    identity: Arc<()>,
    address: crate::NestedCellAddress,
    format: crate::DocumentFormat,
    text: String,
    token: String,
}

impl NestedTopCaptionRemoval {
    pub(crate) fn is_top(&self) -> bool {
        self.direction == crate::NestedVerticalCaption::Top
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

fn canonical_hwpx_caption_removal_ids(
    document: &::rhwp::model::document::Document,
    section: &mut ::rhwp::model::document::Section,
    path: &[(usize, usize, usize)],
    anchor: BodyParagraph,
) -> bool {
    fn header_matches(paragraph: &Paragraph, id: u32) -> bool {
        let header = paragraph.raw_header_extra.as_slice();
        header.len() == 10 && header[..6] == [0; 6] && header[6..] == id.to_le_bytes()
    }

    fn shift(paragraph: &mut Paragraph, id: u32) -> bool {
        if !header_matches(paragraph, id) { return false; }
        paragraph.raw_header_extra[6..10].copy_from_slice(&(id - 1).to_le_bytes());
        true
    }

    use ::rhwp::model::document::{HWP3_ORIGIN_HWPX_MARKER_PATH, HWP5_ORIGIN_HWPX_MARKER_PATH};
    // Package extensions can contain references to these IDs. Keep them outside
    // this proof. The standard settings caret addresses the body list by ordinal.
    if document.sections.len() != 1 || anchor != (BodyParagraph { section: 0, paragraph: 0 })
        || !section.section_def.master_pages.is_empty()
        || document.hwpx_aux_entries.iter().any(|(path, bytes)| match path.as_str() {
            "version.xml" | "Preview/PrvText.txt" | "Preview/PrvImage.png"
            | HWP3_ORIGIN_HWPX_MARKER_PATH | HWP5_ORIGIN_HWPX_MARKER_PATH => false,
            "settings.xml" => !std::str::from_utf8(bytes).ok().is_some_and(|xml| {
                let Some((_, tail)) = xml.split_once("<ha:CaretPosition listIDRef=\"0\" paraIDRef=\"0\" pos=\"") else { return false; };
                let Some(position) = tail.strip_suffix("\"/></ha:HWPApplicationSetting>") else { return false; };
                !position.is_empty() && position.bytes().all(|byte| byte.is_ascii_digit())
                    && xml.matches('<').count() == 4
            }),
            "Contents/content.hpf" => !std::str::from_utf8(bytes).ok().is_some_and(|xml| {
                let lower = xml.to_ascii_lowercase();
                !lower.contains("paraid") && !lower.contains("paragraphid") && !lower.contains("javascript")
            }),
            _ => true,
        })
    {
        return false;
    }
    let [(2, 0, 1), (0, 0, 0)] = path else { return false; };
    let [body] = section.paragraphs.as_mut_slice() else { return false; };
    let [Control::SectionDef(section_def), Control::ColumnDef(_), Control::Table(outer)] =
        body.controls.as_mut_slice() else { return false; };
    if !section_def.master_pages.is_empty() || outer.caption.is_some() || (outer.row_count, outer.col_count) != (1, 2) {
        return false;
    }
    let [owner, sibling] = outer.cells.as_mut_slice() else { return false; };
    if (owner.row, owner.col, sibling.row, sibling.col) != (0, 0, 0, 1) { return false; }
    let [lead, host] = owner.paragraphs.as_mut_slice() else { return false; };
    let [sibling] = sibling.paragraphs.as_mut_slice() else { return false; };
    if !lead.controls.is_empty() || !sibling.controls.is_empty() || !header_matches(lead, 0) { return false; }
    let [Control::Table(target)] = host.controls.as_mut_slice() else { return false; };
    if (target.row_count, target.col_count, target.cells.len()) != (2, 2, 4) || target.caption.is_some() {
        return false;
    }
    // Each containing paragraph gets its ID after serializing its child table.
    for (index, cell) in target.cells.iter_mut().enumerate() {
        let [paragraph] = cell.paragraphs.as_mut_slice() else { return false; };
        if (usize::from(cell.row), usize::from(cell.col)) != (index / 2, index % 2)
            || !paragraph.controls.is_empty() || !shift(paragraph, index as u32 + 2)
        {
            return false;
        }
    }
    shift(host, 6) && shift(sibling, 7) && shift(body, 8)
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct TableOwnerStep {
    pub control: usize,
    pub cell: usize,
    pub paragraph: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedTableOwner {
    pub anchor: BodyParagraph,
    /// Outer-to-inner route to the paragraph owning this table.
    pub ancestors: Vec<TableOwnerStep>,
    pub control: usize,
}

/// Read-only comparison for the existing split, single-line top caption edit.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NestedTopCaptionEvidence<const RUNS: usize = 3> {
    pub format: crate::DocumentFormat,
    pub owner: ProjectedTableOwner,
    pub text: String,
    pub resolved_format: [u8; 32],
    pub caption_width: u32,
    pub caption_max_width: u32,
    pub caption_spacing: i16,
    pub runs: [CaptionRunGeometry; RUNS],
}

/// Comparison evidence for a spaced, single-run nested bottom caption.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NestedBottomCaptionEvidence {
    pub format: crate::DocumentFormat,
    pub owner: ProjectedTableOwner,
    pub text: String,
    pub resolved_format: [u8; 32],
    pub caption_width: u32,
    pub caption_max_width: u32,
    pub caption_spacing: i16,
    pub run: CaptionRunGeometry,
    pub cells: Vec<BottomCaptionCellGeometry>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BottomCaptionCellGeometry {
    pub owner: ProjectedTableOwner,
    pub model_cell: usize,
    pub rows: Range<u32>,
    pub columns: Range<u32>,
    /// Page-local x, y, width and height in millionths of a DIP.
    pub bounds: [i64; 4],
}

fn caption_coordinate(value: f64) -> Option<i64> {
    let scaled = (value * 1_000_000.0).round();
    (scaled.abs() < i64::MAX as f64).then_some(scaled as i64)
}

/// Page-local geometry in millionths of a DIP.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CaptionRunGeometry {
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
    pub baseline: i64,
}

impl CaptionRunGeometry {
    fn capture(run: &crate::PageTextRun) -> Option<Self> {
        Some(Self {
            x: caption_coordinate(run.bounds.x)?, y: caption_coordinate(run.bounds.y)?,
            width: caption_coordinate(run.bounds.width)?, height: caption_coordinate(run.bounds.height)?,
            baseline: caption_coordinate(run.baseline_y)?,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectedCellText {
    pub paragraph: usize,
    /// Unicode scalar indices in the original cell paragraph.
    pub characters: Range<usize>,
    /// UTF-8 byte position of the verified run start in its source paragraph.
    pub byte_start: usize,
    pub bounds: crate::Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectedTableCell {
    pub owner: ProjectedTableOwner,
    /// Canonical model cell index, including for merged cells.
    pub model_cell: usize,
    /// The Cartesian product gives all grid aliases, including the canonical origin.
    pub rows: Range<u32>,
    pub columns: Range<u32>,
    pub bounds: crate::Rect,
    pub page_fragment: bool,
    pub text: Vec<ProjectedCellText>,
    /// Read-only text in a proven second-page repetition.
    pub repeated_title: Option<crate::Rect>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectedRightCaption {
    pub anchor: BodyParagraph,
    pub ancestors: Vec<TableOwnerStep>,
    pub control: usize,
    /// A verified single caption run, starting at its first visible character.
    pub bounds: crate::Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectedRightTextBox {
    pub owner: crate::BodyObjectAddress,
    pub bounds: crate::Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TableCellPage {
    pub index: u32,
    /// Render order, including distinct visible fragments of the same model cell.
    pub cells: Vec<ProjectedTableCell>,
    pub right_text_boxes: Vec<ProjectedRightTextBox>,
    pub right_captions: Vec<ProjectedRightCaption>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CaptionEdit {
    BottomEnd,
    EqualLength,
    AsciiEnd,
    HangulEnd,
}

fn lower_caption_touches_own_cell(
    caption: &ProjectedRightCaption, cell: &ProjectedTableCell, overlap: crate::Rect,
) -> bool {
    // An attached lower caption and its own last row can share a vertical
    // edge whose computed positions differ by floating-point rounding.
    let bounds = caption.bounds;
    caption.anchor == cell.owner.anchor && caption.ancestors == cell.owner.ancestors
        && caption.control == cell.owner.control && !cell.page_fragment
        && cell.bounds.y < bounds.y
        && overlap.height <= bounds.y.abs().max(1.0) * 4.0 * f64::EPSILON
}

fn lower_caption_intersects_object(node: &RenderNode, bounds: crate::Rect) -> bool {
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
    (object && super::intersect_rects(page_rect(node.bbox), bounds).is_some())
        || node.children.iter().any(|child| lower_caption_intersects_object(child, bounds))
}

/// Splits a resolved nested path into the owner steps above its table, the table's
/// control and the selected model cell. A body table alone has no nested owner.
fn nested_owner_steps(path: &[(usize, usize, usize)]) -> Option<(Vec<TableOwnerStep>, usize, usize)> {
    let (&(control, cell, _), ancestors) = path.split_last()?;
    if ancestors.is_empty() { return None; }
    let steps = ancestors.iter().map(|&(control, cell, paragraph)| TableOwnerStep { control, cell, paragraph }).collect();
    Some((steps, control, cell))
}

/// Whether `cell` contains the table below `ancestors`: the body table cell, or an owner
/// cell at any nested level down to the direct parent. At depth one only the parent cell matches.
fn is_owner_chain_cell(cell: &ProjectedTableCell, anchor: BodyParagraph, ancestors: &[TableOwnerStep]) -> bool {
    cell.owner.anchor == anchor && ancestors.iter().enumerate().any(|(depth, step)| {
        cell.owner.ancestors.as_slice() == &ancestors[..depth]
            && cell.owner.control == step.control && cell.model_cell == step.cell
    })
}

fn check_caption_clearance(
    projected: &(crate::PageLayout, TableCellPage, ProjectedRightCaption),
    ancestors: &[TableOwnerStep], is_bottom: bool,
) -> Result<(), crate::EditDocumentError> {
    use crate::EditDocumentError::UnsupportedContent;
    let (layout, page, caption) = projected;
    let bounds = caption.bounds;
    let target = |run: &crate::PageTextRun| run.bounds == bounds && run.text.is_empty();
    let text_runs = &layout.pages[0].text;
    if text_runs.iter().filter(|run| target(run)).count() != 1
        || text_runs.iter().any(|run| !target(run) && !run.text.trim().is_empty()
            && super::intersect_rects(run.bounds, bounds).is_some())
        || page.cells.iter().any(|cell| {
            !is_owner_chain_cell(cell, caption.anchor, ancestors)
                && super::intersect_rects(cell.bounds, bounds).is_some_and(|overlap| {
                    !is_bottom || !lower_caption_touches_own_cell(caption, cell, overlap)
                })
        })
    {
        return Err(UnsupportedContent);
    }
    Ok(())
}

impl EngineDocument {
    pub(crate) fn prepare_nested_vertical_caption_creation(
        &self, page: u32, address: &crate::NestedCellAddress, direction: crate::NestedVerticalCaption,
    ) -> Result<NestedVerticalCaptionCreation, crate::EditDocumentError> {
        use crate::EditDocumentError::UnsupportedContent;
        let format = self.opened_format.ok_or(UnsupportedContent)?;
        if page >= self.core.page_count() || self.core.page_count() > MAX_CAPTION_PAGES || address.path.len() < 2 {
            return Err(UnsupportedContent);
        }
        let (_, path) = super::nested_cell::resolve_leaf_model(&self.core, address)?;
        let anchor = address.anchor;
        let evidence = self.core.inspect_nested_vertical_caption_creation_native(anchor.section, anchor.paragraph, &path, direction == crate::NestedVerticalCaption::Top)
            .map_err(|error| { report("creation inspection in the engine", &error); UnsupportedContent })?;
        let token = evidence["token"].as_str().ok_or(UnsupportedContent)?.to_owned();
        if evidence["page"] != page {
            report("creation inspection", format!("owner page {} differs from page {page}", evidence["page"]));
            return Err(UnsupportedContent);
        }
        Ok(NestedVerticalCaptionCreation {
            identity: Arc::clone(&self.page_hide_identity), address: address.clone(), format, token, direction,
        })
    }

    pub(crate) fn create_nested_vertical_caption(
        &mut self, page: u32, address: &crate::NestedCellAddress, approval: NestedVerticalCaptionCreation, text: &str,
    ) -> Result<(), crate::EditDocumentError> {
        use crate::EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        use super::preservation::{copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild};
        use ::rhwp::model::raw_provenance::{record_digest, section_model_digest};
        const FLAG: u32 = 1 << 29;

        if !Arc::ptr_eq(&self.page_hide_identity, &approval.identity) || address != &approval.address
            || text.is_empty() || text.trim() != text || text.chars().count() > 160
            || text.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}' | '\u{fffc}'))
        {
            return Err(InvalidRange);
        }
        let current = self.prepare_nested_vertical_caption_creation(page, address, approval.direction)?;
        if current.token != approval.token || current.format != approval.format { return Err(InvalidRange); }
        let (_, path) = super::nested_cell::resolve_leaf_model(&self.core, address)?;
        let anchor = address.anchor;
        let document = self.core.document();
        let section = &document.sections[anchor.section];
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            report("creation", "the section cannot be rebuilt from its model");
            return Err(UnsupportedContent);
        }
        let hwp = approval.format == crate::DocumentFormat::Hwp;
        // After the same-format save, the section without the caption must equal the section
        // before the edit. HWPX renumbers paragraph IDs on every save, so they are left out.
        let comparable = move |section: ::rhwp::model::document::Section| -> Option<[u8; 32]> {
            let section = if hwp { section } else { without_hwpx_paragraph_ids(section)? };
            Some(section_model_digest(&section))
        };
        let original = comparable(copy_section_model(section)).ok_or_else(|| {
            report("creation", "the section holds a control whose HWPX paragraph IDs cannot be compared");
            UnsupportedContent
        })?;
        let neighbors = other_section_state(document, anchor.section);
        let resources = document_resource_state(document);
        let top = approval.direction == crate::NestedVerticalCaption::Top;
        let direction = if top { ::rhwp::model::shape::CaptionDirection::Top } else { ::rhwp::model::shape::CaptionDirection::Bottom };
        let request = serde_json::json!({"token": approval.token, "text": text}).to_string();
        let pages = self.core.page_count();
        let other_pages = |doc: &Self| (0..pages).filter(|other| *other != page)
            .map(|other| doc.layout(PageRange(other..other + 1)).map_err(|_| EditFailed))
            .collect::<Result<Vec<_>, _>>();
        let others_before = other_pages(self)?;
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| {
            let target = path_table_mut(&mut expected.paragraphs[anchor.paragraph], &path).ok_or(UnsupportedContent)?;
            let flags = target.common.attr;
            if target.caption.is_some() || flags & FLAG != 0 || (hwp && (target.attr != flags
                || target.raw_ctrl_data.get(..4) != Some(flags.to_le_bytes().as_slice())
                || target.raw_ctrl_seal != Some(record_digest(&target.common))))
            {
                report("creation", "the table already has a caption or its HWP header is out of sync");
                return Err(UnsupportedContent);
            }
            self.core.create_nested_vertical_caption_native(anchor.section, anchor.paragraph, &path, &request, top)
                .map_err(|error| { report("creation in the engine", &error); EditFailed })?;
            let live = self.core.document();
            let live_section = &live.sections[anchor.section];
            let table = path_table(&live_section.paragraphs[anchor.paragraph], &path).ok_or(EditFailed)?;
            let caption = table.caption.as_ref().ok_or(EditFailed)?;
            let [paragraph] = caption.paragraphs.as_slice() else { return Err(EditFailed); };
            if caption.direction != direction || caption.spacing != 283
                || caption.width != target.common.width || caption.max_width != target.common.width
                || caption.include_margin || paragraph.text != text || !paragraph.controls.is_empty()
            {
                report("created caption", "direction, spacing, width or text differs from the request");
                return Err(EditFailed);
            }
            let created = caption.clone();
            target.caption = Some(created.clone());
            target.common.attr |= FLAG;
            if hwp {
                target.attr = target.common.attr;
                target.raw_ctrl_data[..4].copy_from_slice(&target.common.attr.to_le_bytes());
                target.raw_ctrl_seal = Some(record_digest(&target.common));
            }
            let digest = section_model_digest(&expected);
            if self.core.page_count() != pages {
                report("live document", "the page count changed");
                return Err(EditFailed);
            }
            if live.sections.get(anchor.section).map(section_model_digest) != Some(digest) {
                report("live section", "something other than the new caption changed");
                return Err(EditFailed);
            }
            if other_section_state(live, anchor.section) != neighbors || document_resource_state(live) != resources {
                report("live document", "another section or a shared resource changed");
                return Err(EditFailed);
            }
            if other_pages(self)? != others_before {
                report("live document", "another page changed");
                return Err(EditFailed);
            }
            let saved = self.encode(approval.format).map_err(|_| { report("same-format save", "encoding failed"); EditFailed })?;
            let reopened = Self::open(&saved).map_err(|_| { report("same-format save", "the saved bytes do not reopen"); EditFailed })?;
            let model = reopened.core.document();
            if reopened.core.page_count() != pages || other_section_state(model, anchor.section) != neighbors
                || document_resource_state(model) != resources
            {
                report("reopened document", "the page count, another section or a shared resource changed");
                return Err(EditFailed);
            }
            // The saved caption keeps the live content; without it the section is the one before the edit.
            let mut kept = copy_section_model(model.sections.get(anchor.section).ok_or(EditFailed)?);
            let host = kept.paragraphs.get_mut(anchor.paragraph).ok_or(EditFailed)?;
            let table = path_table_mut(host, &path).ok_or(EditFailed)?;
            let stored = table.caption.take().ok_or(EditFailed)?;
            if !same_caption_content(&stored, &created) {
                report("reopened caption", "its content differs from the live caption");
                return Err(EditFailed);
            }
            // The caption flag is an HWP CTRL_HEADER bit. HWPX rebuilds `common.attr` from the
            // placement attributes alone, so a reopened HWPX table never carries it.
            if hwp && table.common.attr & FLAG == 0 {
                report("reopened caption", "the HWP caption flag is missing");
                return Err(EditFailed);
            }
            table.common.attr &= !FLAG;
            if hwp {
                table.attr = table.common.attr;
                let head = table.raw_ctrl_data.get_mut(..4).ok_or(EditFailed)?;
                head.copy_from_slice(&table.common.attr.to_le_bytes());
                table.raw_ctrl_seal = Some(record_digest(&table.common));
            }
            if comparable(kept) != Some(original) {
                report("reopened section", "without the caption it differs from the section before the edit");
                return Err(EditFailed);
            }
            if self.layout(PageRange(0..pages)).map_err(|_| EditFailed)? != reopened.layout(PageRange(0..pages)).map_err(|_| EditFailed)? {
                report("reopened layout", "a page differs from the live layout");
                return Err(EditFailed);
            }
            if self.project_table_cells(PageRange(0..pages)).map_err(|_| EditFailed)?
                != reopened.project_table_cells(PageRange(0..pages)).map_err(|_| EditFailed)?
            {
                report("reopened cells", "a projected table cell differs from the live projection");
                return Err(EditFailed);
            }
            Ok(())
        })();
        let restored = result.is_ok() || self.restore_checkpoint(&checkpoint).is_ok();
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        if !restored { return Err(RecoveryFailed); }
        result
    }
    pub(crate) fn prepare_nested_vertical_caption_removal(
        &self, page: u32, address: &crate::NestedCellAddress, direction: crate::NestedVerticalCaption,
    ) -> Result<NestedTopCaptionRemoval, crate::EditDocumentError> {
        use crate::EditDocumentError::UnsupportedContent;
        let format = self.opened_format.ok_or(UnsupportedContent)?;
        if page >= self.core.page_count() || self.core.page_count() > MAX_CAPTION_PAGES || address.path.len() < 2 {
            return Err(UnsupportedContent);
        }
        let (_, path) = super::nested_cell::resolve_leaf_model(&self.core, address)?;
        let anchor = address.anchor;
        let evidence = self.core.inspect_nested_vertical_caption_removal_native(anchor.section, anchor.paragraph, &path, direction == crate::NestedVerticalCaption::Top)
            .map_err(|error| { report("removal inspection in the engine", &error); UnsupportedContent })?;
        let (Some(text), Some(token)) = (evidence["text"].as_str(), evidence["token"].as_str())
            else { return Err(UnsupportedContent); };
        if evidence["page"] != page { return Err(UnsupportedContent); }
        Ok(NestedTopCaptionRemoval {
            identity: Arc::clone(&self.page_hide_identity), address: address.clone(), format,
            text: text.to_owned(), token: token.to_owned(), direction,
        })
    }

    pub(crate) fn remove_nested_vertical_caption(
        &mut self, page: u32, address: &crate::NestedCellAddress, approval: NestedTopCaptionRemoval,
    ) -> Result<(), crate::EditDocumentError> {
        use crate::EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        use super::preservation::{copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild};
        use ::rhwp::model::raw_provenance::{record_digest, section_model_digest};

        if !Arc::ptr_eq(&self.page_hide_identity, &approval.identity) || address != &approval.address {
            return Err(InvalidRange);
        }
        let current = self.prepare_nested_vertical_caption_removal(page, address, approval.direction)?;
        if current.token != approval.token || current.text != approval.text || current.format != approval.format {
            return Err(InvalidRange);
        }
        let (_, path) = super::nested_cell::resolve_leaf_model(&self.core, address)?;
        let anchor = address.anchor;
        let document = self.core.document();
        let section = &document.sections[anchor.section];
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(UnsupportedContent);
        }
        let table = path_table_mut(&mut expected.paragraphs[anchor.paragraph], &path).ok_or(UnsupportedContent)?;
        const CAPTION_FLAG: u32 = 1 << 29;
        let original_attr = table.common.attr;
        let hwp = approval.format == crate::DocumentFormat::Hwp;
        if hwp && (original_attr & CAPTION_FLAG == 0 || table.attr != original_attr
            || table.raw_ctrl_data.get(..4) != Some(original_attr.to_le_bytes().as_slice())
            || table.raw_ctrl_seal != Some(record_digest(&table.common)))
        {
            return Err(UnsupportedContent);
        }
        let canonical_hwpx_caption = !hwp && approval.direction == crate::NestedVerticalCaption::Top && table.caption.as_ref().is_some_and(|caption| {
            matches!(caption.paragraphs.as_slice(), [paragraph]
                if paragraph.controls.is_empty()
                    && paragraph.raw_header_extra.as_slice() == [0, 0, 0, 0, 0, 0, 1, 0, 0, 0])
        });
        table.caption = None;
        table.common.attr &= !CAPTION_FLAG;
        if hwp {
            // HWP reparsing derives Table.attr and the seal from the CTRL_HEADER.
            table.attr = table.common.attr;
            table.raw_ctrl_data[..4].copy_from_slice(&table.common.attr.to_le_bytes());
            table.raw_ctrl_seal = Some(record_digest(&table.common));
        }
        let live_digest = section_model_digest(&expected);
        // A standard HWPX save renumbers paragraph IDs, so outside the canonical shape below the
        // reopened section is compared without them. Taken before that shape shifts any ID.
        let expected_without_ids = if hwp { None } else {
            Some(without_hwpx_paragraph_ids(expected.clone()).map(|section| section_model_digest(&section)).ok_or_else(|| {
                report("removal", "the section holds a control whose HWPX paragraph IDs cannot be compared");
                UnsupportedContent
            })?)
        };
        let canonical = canonical_hwpx_caption
            && canonical_hwpx_caption_removal_ids(document, &mut expected, &path, anchor);
        let reopened_digest = if canonical { section_model_digest(&expected) } else { live_digest };
        let neighbors = other_section_state(document, anchor.section);
        let resources = document_resource_state(document);
        let request = serde_json::json!({"token": approval.token}).to_string();
        let pages = self.core.page_count();
        let other_pages = |doc: &Self| (0..pages).filter(|other| *other != page)
            .map(|other| doc.layout(PageRange(other..other + 1)).map_err(|_| EditFailed))
            .collect::<Result<Vec<_>, _>>();
        let others_before = other_pages(self)?;
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| {
            self.core.remove_nested_vertical_caption_native(anchor.section, anchor.paragraph, &path, &request, approval.direction == crate::NestedVerticalCaption::Top)
                .map_err(|error| { report("removal in the engine", &error); EditFailed })?;
            let verify = |stage: &str, doc: &Self, digest: Option<[u8; 32]>| {
                let model = doc.core.document();
                let section = model.sections.get(anchor.section);
                let matches = match digest {
                    Some(digest) => section.map(section_model_digest) == Some(digest),
                    // HWPX outside the canonical shape: every paragraph ID is left out.
                    None => section.map(copy_section_model).and_then(without_hwpx_paragraph_ids)
                        .map(|section| section_model_digest(&section)) == expected_without_ids,
                };
                if doc.core.page_count() != pages || !matches
                    || other_section_state(model, anchor.section) != neighbors
                    || document_resource_state(model) != resources
                {
                    report(stage, "the page count, the section without the caption, another section or a shared resource differs");
                    return Err(EditFailed);
                }
                Ok(())
            };
            verify("live document", self, Some(live_digest))?;
            if other_pages(self)? != others_before {
                report("live document", "another page changed");
                return Err(EditFailed);
            }
            let saved = self.encode(approval.format).map_err(|_| { report("same-format save", "encoding failed"); EditFailed })?;
            let reopened = Self::open(&saved).map_err(|_| { report("same-format save", "the saved bytes do not reopen"); EditFailed })?;
            verify("reopened document", &reopened, if hwp || canonical { Some(reopened_digest) } else { None })?;
            if self.layout(PageRange(0..pages)).map_err(|_| EditFailed)?
                != reopened.layout(PageRange(0..pages)).map_err(|_| EditFailed)?
            {
                report("reopened layout", "a page differs from the live layout");
                return Err(EditFailed);
            }
            if self.project_table_cells(PageRange(0..pages)).map_err(|_| EditFailed)?
                != reopened.project_table_cells(PageRange(0..pages)).map_err(|_| EditFailed)?
            {
                report("reopened cells", "a projected table cell differs from the live projection");
                return Err(EditFailed);
            }
            Ok(())
        })();
        let restored = result.is_ok() || self.restore_checkpoint(&checkpoint).is_ok();
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        if !restored { return Err(RecoveryFailed); }
        result
    }

    pub(crate) fn replace_positioned_nested_caption(
        &mut self, page: u32, address: &crate::NestedCellAddress, source: &str, replacement: &str,
        direction: crate::NestedCaptionDirection,
    ) -> Result<bool, crate::EditDocumentError> {
        self.replace_nested_caption_checked(page, address, source, replacement, direction, CaptionEdit::EqualLength)
    }

    pub(crate) fn change_nested_top_caption_end(
        &mut self, page: u32, address: &crate::NestedCellAddress, source: &str, replacement: &str,
    ) -> Result<bool, crate::EditDocumentError> {
        use crate::{NestedCaptionDirection, NestedVerticalCaption};
        self.replace_nested_caption_checked(page, address, source, replacement,
            NestedCaptionDirection::Vertical(NestedVerticalCaption::Top), CaptionEdit::AsciiEnd)
    }

    pub(crate) fn change_nested_top_caption_hangul_end(
        &mut self, page: u32, address: &crate::NestedCellAddress, source: &str, replacement: &str,
    ) -> Result<bool, crate::EditDocumentError> {
        use crate::{NestedCaptionDirection, NestedVerticalCaption};
        self.replace_nested_caption_checked(page, address, source, replacement,
            NestedCaptionDirection::Vertical(NestedVerticalCaption::Top), CaptionEdit::HangulEnd)
    }

    pub(crate) fn change_nested_bottom_caption_end(
        &mut self, page: u32, address: &crate::NestedCellAddress, source: &str, replacement: &str,
    ) -> Result<bool, crate::EditDocumentError> {
        self.replace_nested_caption_checked(page, address, source, replacement,
            crate::NestedCaptionDirection::Vertical(crate::NestedVerticalCaption::Bottom),
            CaptionEdit::BottomEnd)
    }

    fn replace_nested_caption_checked(
        &mut self, page: u32, address: &crate::NestedCellAddress, source: &str, replacement: &str,
        direction: crate::NestedCaptionDirection, edit: CaptionEdit,
    ) -> Result<bool, crate::EditDocumentError> {
        use crate::EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        use super::preservation::{character_shapes, copy_section_model, document_resource_state,
            other_section_state, raw_section_can_rebuild};
        use ::rhwp::model::{raw_provenance::section_model_digest, style::Alignment};

        let format = self.opened_format.ok_or(UnsupportedContent)?;
        let end_edit = edit == CaptionEdit::AsciiEnd;
        let bottom_hangul = edit == CaptionEdit::BottomEnd
            && crate::is_manual_nested_hangul_caption_end_change(source, replacement)
            && !crate::is_nested_hangul_caption_end_change(source, replacement);
        let matches_edit = match edit {
            CaptionEdit::EqualLength => source.chars().map(char::len_utf16).eq(replacement.chars().map(char::len_utf16)),
            CaptionEdit::AsciiEnd => crate::is_nested_caption_end_change(source, replacement),
            CaptionEdit::BottomEnd => bottom_hangul || crate::is_nested_caption_end_change(source, replacement),
            CaptionEdit::HangulEnd => crate::is_manual_nested_hangul_caption_end_change(source, replacement),
        };
        let plain_hangul = bottom_hangul || (edit == CaptionEdit::HangulEnd
            && !crate::is_nested_hangul_caption_end_change(source, replacement));
        if page != 0 || self.core.page_count() != 1 || source.is_empty()
            || replacement.trim() != replacement || replacement.chars().any(char::is_control)
            || !matches_edit
            || self.nested_table_caption_with_mode(page, address, end_edit)?.1 != source
        {
            return Err(InvalidRange);
        }
        let (_, path) = super::nested_cell::resolve_leaf_model(&self.core, address)?;
        // The owner chain runs from the body table down to the caption's own table, at any depth.
        let (ancestors, inner, _) = nested_owner_steps(&path).ok_or(InvalidRange)?;
        let layout = |doc: &Self, text| {
            let mut projected = doc.nested_caption_edit_layout(
                address.anchor, &ancestors, inner, text, end_edit, edit == CaptionEdit::BottomEnd || plain_hangul, None,
            )?;
            if matches!(edit, CaptionEdit::HangulEnd | CaptionEdit::BottomEnd) {
                check_caption_clearance(&projected, &ancestors, edit == CaptionEdit::BottomEnd)?;
                let bounds = projected.2.bounds;
                let run = projected.0.pages[0].text.iter_mut()
                    .find(|run| run.bounds == bounds && run.text.is_empty()).ok_or(UnsupportedContent)?;
                let center = ((bounds.x + bounds.width / 2.0) * 1000000.0).round() / 1000000.0;
                run.bounds.x = center;
                run.bounds.width = 0.0;
                projected.2.bounds = run.bounds;
            } else if edit == CaptionEdit::EqualLength {
                // The same glyphs summed in another order can differ in the last bit, so the
                // blanked run is compared at the end edits' micro-DIP precision.
                let bounds = projected.2.bounds;
                let run = projected.0.pages[0].text.iter_mut()
                    .find(|run| run.bounds == bounds && run.text.is_empty()).ok_or(UnsupportedContent)?;
                let micro = |value: f64| (value * 1000000.0).round() / 1000000.0;
                run.bounds = crate::Rect {
                    x: micro(bounds.x), y: micro(bounds.y), width: micro(bounds.width), height: micro(bounds.height),
                };
                projected.2.bounds = run.bounds;
            }
            Ok(projected)
        };
        let before = layout(self, source).map_err(|error| { report("text edit layout before the edit", &error); error })?;
        let document = self.core.document();
        let section = &document.sections[address.anchor.section];
        if !raw_section_can_rebuild(section, &copy_section_model(section)) {
            return Err(UnsupportedContent);
        }
        let neighbors = other_section_state(document, address.anchor.section);
        let resources = document_resource_state(document);
        let mut updated = document.clone();
        let section = &mut updated.sections[address.anchor.section];
        let host = section.paragraphs.get_mut(address.anchor.paragraph).ok_or(UnsupportedContent)?;
        if plain_hangul {
            // A plain Hangul end edit refuses a locked table anywhere from the body table down.
            let shared: &Paragraph = host;
            if (1..=path.len()).any(|depth| path_table(shared, &path[..depth]).is_none_or(|table| table.common.locked)) {
                return Err(UnsupportedContent);
            }
        }
        let inner_table = path_table_mut(host, &path).ok_or(UnsupportedContent)?;
        let caption = inner_table.caption.as_mut().ok_or(UnsupportedContent)?;
        let [paragraph] = caption.paragraphs.as_mut_slice() else { return Err(UnsupportedContent); };
        let shapes = character_shapes(paragraph).ok_or(UnsupportedContent)?;
        if caption.direction != caption_direction(direction) || paragraph.line_segs.len() != 1
            || (plain_hangul && !paragraph.controls.is_empty())
            || super::has_unmapped_annotations(paragraph)
            || shapes.first().is_none_or(|first| shapes.iter().any(|shape| shape != first))
            || document.doc_info.para_shapes.get(paragraph.para_shape_id as usize).is_none_or(|shape|
                matches!(direction, crate::NestedCaptionDirection::Vertical(_)) && shape.alignment != Alignment::Center)
        {
            return Err(UnsupportedContent);
        }
        if source == replacement { return Ok(false); }
        if edit != CaptionEdit::EqualLength {
            let count = source.chars().count();
            if let Some(extra) = replacement.strip_prefix(source) {
                paragraph.insert_text_at(count, extra);
            } else {
                paragraph.delete_text_at(count - 1, 1);
            }
        } else {
            paragraph.text = replacement.to_owned();
        }
        section.raw_stream = None;
        section.raw_provenance = None;
        let expected = section_model_digest(section);

        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        self.core.set_document(updated);
        let result = (|| {
            let verify = |stage: &str, doc: &Self| {
                let read = doc.nested_table_caption_with_mode(0, address, end_edit)
                    .map_err(|error| { report(stage, format!("the caption does not read back: {error:?}")); error })?.1;
                if read != replacement {
                    report(stage, format!("the caption reads {read:?}"));
                    return Err(EditFailed);
                }
                let after = layout(doc, replacement)
                    .map_err(|error| { report(stage, format!("the caption layout does not project: {error:?}")); error })?;
                if after != before {
                    let (old, new) = (&before.0.pages[0].text, &after.0.pages[0].text);
                    let detail = match old.iter().zip(new).position(|(left, right)| left != right) {
                        Some(index) => format!("run {index} moved: {:?} {:?} -> {:?} {:?}",
                            old[index].text, old[index].bounds, new[index].text, new[index].bounds),
                        None if old.len() != new.len() => format!("run count {} -> {}", old.len(), new.len()),
                        None if before.1 != after.1 => "a projected cell changed".to_owned(),
                        None => format!("caption bounds {:?} -> {:?}", before.2.bounds, after.2.bounds),
                    };
                    report(stage, detail);
                    return Err(EditFailed);
                }
                if section_model_digest(&doc.core.document().sections[address.anchor.section]) != expected {
                    report(stage, "the section differs from the expected text edit");
                    return Err(EditFailed);
                }
                Ok(())
            };
            verify("text edit in the live document", self)?;
            let live = self.core.document();
            if other_section_state(live, address.anchor.section) != neighbors || document_resource_state(live) != resources {
                report("text edit in the live document", "another section or a shared resource changed");
                return Err(EditFailed);
            }
            let saved = self.encode(format).map_err(|_| { report("text edit save", "encoding failed"); EditFailed })?;
            let reopened = Self::open(&saved).map_err(|_| { report("text edit save", "the saved bytes do not reopen"); EditFailed })?;
            verify("text edit after the same-format save", &reopened)?;
            Ok(true)
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result
    }

    fn nested_caption_edit_layout(
        &self, anchor: BodyParagraph, ancestors: &[TableOwnerStep], control: usize, text: &str, end_edit: bool,
        check_lower_objects: bool,
        evidence: Option<&mut Vec<CaptionRunGeometry>>,
    ) -> Result<(crate::PageLayout, TableCellPage, ProjectedRightCaption), crate::EditDocumentError> {
        use crate::EditDocumentError::{EditFailed, UnsupportedContent};
        let mut layout = self.layout(PageRange(0..1)).map_err(|_| EditFailed)?;
        if layout.total_pages != 1 { return Err(UnsupportedContent); }
        let page = self.project_table_cells(PageRange(0..1)).map_err(|_| EditFailed)?.remove(0);
        let tree = self.core.build_page_render_tree(0).map_err(|_| EditFailed)?;
        let paper = page_rect(tree.root.bbox);
        let mut captions = Vec::new();
        collect_captions_with_mode(self, &tree.root, paper, paper, false, &page.cells, &mut captions, false, end_edit);
        let mut matches = captions.into_iter().filter(|caption|
            caption.anchor == anchor && caption.ancestors.as_slice() == ancestors && caption.control == control);
        let mut caption = matches.next().ok_or(UnsupportedContent)?;
        if matches.next().is_some() { return Err(UnsupportedContent); }
        if check_lower_objects && lower_caption_intersects_object(&tree.root, caption.bounds) {
            return Err(UnsupportedContent);
        }
        if end_edit {
            let bounds = caption.bounds;
            let belongs_to_line = |run: &crate::PageTextRun| {
                run.bounds.y == bounds.y && run.bounds.height == bounds.height && run.bounds.x >= bounds.x
                    && run.bounds.x + run.bounds.width <= bounds.x + bounds.width + 0.000001
            };
            if layout.pages[0].text.iter().any(|run| !belongs_to_line(run)
                && !run.text.trim().is_empty() && super::intersect_rects(run.bounds, bounds).is_some())
                || page.cells.iter().any(|cell| {
                    !is_owner_chain_cell(cell, anchor, ancestors)
                        && super::intersect_rects(cell.bounds, bounds).is_some()
                })
            {
                return Err(UnsupportedContent);
            }
            let mut runs: Vec<_> = layout.pages[0].text.iter_mut().filter(|run| belongs_to_line(run)).collect();
            runs.sort_by(|a, b| a.bounds.x.total_cmp(&b.bounds.x));
            let [first, emoji, last] = runs.as_mut_slice() else { return Err(UnsupportedContent); };
            if [first.text.as_str(), emoji.text.as_str(), last.text.as_str()].concat() != text {
                return Err(UnsupportedContent);
            }
            if let Some(evidence) = evidence {
                evidence.extend([
                    CaptionRunGeometry::capture(first).ok_or(UnsupportedContent)?,
                    CaptionRunGeometry::capture(emoji).ok_or(UnsupportedContent)?,
                    CaptionRunGeometry::capture(last).ok_or(UnsupportedContent)?,
                ]);
            }
            first.bounds.x = 0.0;
            emoji.bounds.x = 0.0;
            last.bounds.x = 0.0;
            last.bounds.width = 0.0;
            last.text.clear();
            caption.bounds.x = ((bounds.x + bounds.width / 2.0) * 1000000.0).round() / 1000000.0;
            caption.bounds.width = 0.0;
        } else {
            let mut runs = layout.pages[0].text.iter_mut().filter(|run| run.bounds == caption.bounds && run.text == text);
            let run = runs.next().ok_or(UnsupportedContent)?;
            if let Some(evidence) = evidence {
                evidence.push(CaptionRunGeometry::capture(run).ok_or(UnsupportedContent)?);
            }
            run.text.clear();
            if runs.next().is_some() { return Err(UnsupportedContent); }
        }
        Ok((layout, page, caption))
    }

    pub(crate) fn read_nested_table_caption(
        &self, page: u32, address: &crate::NestedCellAddress,
    ) -> Result<&str, crate::EditDocumentError> {
        self.nested_table_caption(page, address).map(|(_, text)| text)
    }

    pub(crate) fn read_positioned_nested_caption(
        &self, page: u32, address: &crate::NestedCellAddress, direction: crate::NestedCaptionDirection,
    ) -> Result<&str, crate::EditDocumentError> {
        let (actual, text) = self.nested_table_caption(page, address)?;
        if actual != caption_direction(direction) {
            return Err(crate::EditDocumentError::UnsupportedContent);
        }
        Ok(text)
    }

    fn nested_table_caption(
        &self, page: u32, address: &crate::NestedCellAddress,
    ) -> Result<(::rhwp::model::shape::CaptionDirection, &str), crate::EditDocumentError> {
        self.nested_table_caption_with_mode(page, address, false)
    }

    pub(crate) fn read_nested_top_caption_for_end_edit(
        &self, page: u32, address: &crate::NestedCellAddress,
    ) -> Result<&str, crate::EditDocumentError> {
        let (direction, text) = self.nested_table_caption_with_mode(page, address, true)?;
        if direction != ::rhwp::model::shape::CaptionDirection::Top {
            return Err(crate::EditDocumentError::UnsupportedContent);
        }
        Ok(text)
    }

    pub(crate) fn nested_top_caption_evidence<const RUNS: usize>(
        &self, page: u32, address: &crate::NestedCellAddress, hangul: bool,
    ) -> Result<NestedTopCaptionEvidence<RUNS>, crate::EditDocumentError> {
        use crate::EditDocumentError::{InvalidRange, UnsupportedContent};
        use ::rhwp::model::style::Alignment;
        if page != 0 || self.core.page_count() != 1 {
            return Err(UnsupportedContent);
        }
        let format = self.opened_format.ok_or(UnsupportedContent)?;
        let text = if hangul {
            let (direction, text) = self.nested_table_caption_with_mode(page, address, false)?;
            if direction != ::rhwp::model::shape::CaptionDirection::Top { return Err(UnsupportedContent); }
            text
        } else {
            self.read_nested_top_caption_for_end_edit(page, address)?
        };
        let (_, path) = super::nested_cell::resolve_leaf_model(&self.core, address)?;
        // The owner is the whole chain from the body table, at any depth; depth one keeps one step.
        let (ancestors, inner, _) = nested_owner_steps(&path).ok_or(InvalidRange)?;
        let host = super::body_paragraph(&self.core, address.anchor).ok_or(InvalidRange)?;
        let table = path_table(host, &path).ok_or(InvalidRange)?;
        let caption = table.caption.as_ref().ok_or(UnsupportedContent)?;
        let [paragraph] = caption.paragraphs.as_slice() else { return Err(UnsupportedContent); };
        let shapes = super::preservation::character_shapes(paragraph).ok_or(UnsupportedContent)?;
        let shape = shapes.first().filter(|first| shapes.iter().all(|shape| shape == *first)).ok_or(UnsupportedContent)?;
        let info = &self.core.document().doc_info;
        if paragraph.line_segs.len() != 1 || super::has_unmapped_annotations(paragraph)
            || info.para_shapes.get(paragraph.para_shape_id as usize).is_none_or(|shape| shape.alignment != Alignment::Center)
        {
            return Err(UnsupportedContent);
        }
        let resolved_format = self.resolved_paragraph_format(paragraph, &[*shape]).ok_or(UnsupportedContent)?;
        let mut runs = Vec::new();
        self.nested_caption_edit_layout(address.anchor, &ancestors, inner, text, !hangul, false, Some(&mut runs))?;
        Ok(NestedTopCaptionEvidence {
            format, owner: ProjectedTableOwner { anchor: address.anchor, ancestors, control: inner },
            text: text.to_owned(), resolved_format, runs: runs.try_into().map_err(|_| UnsupportedContent)?,
            caption_width: caption.width, caption_max_width: caption.max_width,
            caption_spacing: caption.spacing,
        })
    }

    pub(crate) fn nested_bottom_caption_evidence(
        &self, page: u32, address: &crate::NestedCellAddress,
    ) -> Result<NestedBottomCaptionEvidence, crate::EditDocumentError> {
        use crate::EditDocumentError::{InvalidRange, UnsupportedContent};
        use ::rhwp::model::{shape::CaptionDirection, style::Alignment};
        if page != 0 || self.core.page_count() != 1 {
            return Err(UnsupportedContent);
        }
        let format = self.opened_format.ok_or(UnsupportedContent)?;
        let (direction, text) = self.nested_table_caption(page, address)?;
        if direction != CaptionDirection::Bottom {
            return Err(UnsupportedContent);
        }
        let (_, path) = super::nested_cell::resolve_leaf_model(&self.core, address)?;
        // The owner is the whole chain from the body table, at any depth; depth one keeps one step.
        let (ancestors, inner, _) = nested_owner_steps(&path).ok_or(InvalidRange)?;
        let host = super::body_paragraph(&self.core, address.anchor).ok_or(InvalidRange)?;
        let table = path_table(host, &path).ok_or(InvalidRange)?;
        let caption = table.caption.as_ref().ok_or(UnsupportedContent)?;
        let [paragraph] = caption.paragraphs.as_slice() else { return Err(UnsupportedContent); };
        let shapes = super::preservation::character_shapes(paragraph).ok_or(UnsupportedContent)?;
        let shape = shapes.first().filter(|first| shapes.iter().all(|shape| shape == *first))
            .ok_or(UnsupportedContent)?;
        if caption.spacing <= 0 || paragraph.line_segs.len() != 1 || super::has_unmapped_annotations(paragraph)
            || self.core.document().doc_info.para_shapes.get(paragraph.para_shape_id as usize)
                .is_none_or(|shape| shape.alignment != Alignment::Center)
        {
            return Err(UnsupportedContent);
        }
        let resolved_format = self.resolved_paragraph_format(paragraph, &[*shape]).ok_or(UnsupportedContent)?;
        let mut runs = Vec::new();
        let projected = self.nested_caption_edit_layout(address.anchor, &ancestors, inner, text, false, true, Some(&mut runs))?;
        check_caption_clearance(&projected, &ancestors, true)?;
        let [run] = runs.as_slice() else { return Err(UnsupportedContent); };
        let owner = ProjectedTableOwner { anchor: address.anchor, ancestors: ancestors.clone(), control: inner };
        // The evidence holds the caption's own cells and one owner cell per level, in paint order.
        // At depth one that is the parent cell alone, so a recorded digest is unchanged.
        let mut owner_counts = vec![0_usize; ancestors.len()];
        let mut inner_count = 0;
        let mut cells = Vec::new();
        for cell in projected.1.cells {
            if cell.owner == owner {
                inner_count += 1;
            } else if is_owner_chain_cell(&cell, owner.anchor, &ancestors) {
                // A chain cell's own owner has as many steps as its level.
                owner_counts[cell.owner.ancestors.len()] += 1;
            } else {
                continue;
            }
            if cell.page_fragment { return Err(UnsupportedContent); }
            let rect = cell.bounds;
            let bounds = [rect.x, rect.y, rect.width, rect.height]
                .map(caption_coordinate);
            let [Some(x), Some(y), Some(width), Some(height)] = bounds else { return Err(UnsupportedContent); };
            cells.push(BottomCaptionCellGeometry {
                owner: cell.owner, model_cell: cell.model_cell, rows: cell.rows, columns: cell.columns,
                bounds: [x, y, width, height],
            });
        }
        if owner_counts.iter().any(|count| *count != 1) || inner_count == 0 {
            return Err(UnsupportedContent);
        }
        Ok(NestedBottomCaptionEvidence {
            format, owner, text: text.to_owned(), resolved_format,
            caption_width: caption.width, caption_max_width: caption.max_width,
            caption_spacing: caption.spacing, run: *run, cells,
        })
    }

    fn nested_table_caption_with_mode(
        &self, page: u32, address: &crate::NestedCellAddress, end_edit: bool,
    ) -> Result<(::rhwp::model::shape::CaptionDirection, &str), crate::EditDocumentError> {
        use crate::EditDocumentError::{InvalidRange, UnsupportedContent};
        if page >= self.core.page_count() || address.path.len() < 2 {
            return Err(InvalidRange);
        }
        let (_, path) = super::nested_cell::resolve_leaf_model(&self.core, address)?;
        // Every owner step from the body table down binds the caption, so a table two or more
        // levels deep is read through its whole chain. Depth one keeps its single step.
        let (ancestors, inner_control, model_cell) = nested_owner_steps(&path).ok_or(InvalidRange)?;
        let tree = self.core.build_page_render_tree(page).map_err(|_| InvalidRange)?;
        let paper = page_rect(tree.root.bbox);
        let mut cells = Vec::new();
        self.collect_table_cells(&tree.root, page, false, None, Some(paper), &mut cells);
        let matches_owner = |anchor, owner_ancestors: &[TableOwnerStep], control| {
            anchor == address.anchor && owner_ancestors == ancestors.as_slice() && control == inner_control
        };
        if cells.iter().filter(|cell| cell.model_cell == model_cell
            && matches_owner(cell.owner.anchor, &cell.owner.ancestors, cell.owner.control)).count() != 1
        {
            return Err(UnsupportedContent);
        }
        let mut captions = Vec::new();
        collect_captions_with_mode(self, &tree.root, paper, paper, false, &cells, &mut captions, false, end_edit);
        if captions.iter().filter(|caption| matches_owner(caption.anchor, &caption.ancestors, caption.control))
            .count() != 1
        {
            return Err(UnsupportedContent);
        }
        let host = super::body_paragraph(&self.core, address.anchor).ok_or(InvalidRange)?;
        let inner = path_table(host, &path).ok_or(InvalidRange)?;
        let caption = inner.caption.as_ref().ok_or(UnsupportedContent)?;
        let [paragraph] = caption.paragraphs.as_slice() else { return Err(UnsupportedContent); };
        if paragraph.text.contains(char::is_control) {
            return Err(UnsupportedContent);
        }
        Ok((caption.direction, &paragraph.text))
    }

    pub(crate) fn project_table_cells(&self, range: PageRange) -> Result<Vec<TableCellPage>, LayoutDocumentError> {
        let count = self.core.page_count();
        if range.0.start > range.0.end || range.0.end > count {
            return Err(LayoutDocumentError::InvalidPageRange);
        }
        range.0.map(|index| {
            let tree = self.core.build_page_render_tree(index).map_err(|_| LayoutDocumentError::LayoutFailed)?;
            let mut page = TableCellPage { index, cells: Vec::new(), right_text_boxes: Vec::new(), right_captions: Vec::new() };
            let paper = page_rect(tree.root.bbox);
            self.collect_table_cells(&tree.root, index, false, None, Some(paper), &mut page.cells);
            collect_right_captions(self, &tree.root, paper, paper, false, &page.cells, &mut page.right_captions);
            page.right_text_boxes = project_right_text_boxes(self, &tree.root);
            Ok(page)
        }).collect()
    }

    fn collect_table_cells(
        &self, node: &RenderNode, page: u32, in_body: bool,
        enclosing: Option<(&ProjectedTableOwner, usize)>, viewport: Option<crate::Rect>, cells: &mut Vec<ProjectedTableCell>,
    ) {
        if !node.visible || node.editor_only {
            return;
        }
        let viewport = if let RenderNodeType::Body { clip_rect } = &node.node_type {
            let body = viewport.and_then(|viewport| super::intersect_rects(viewport, page_rect(node.bbox)));
            match clip_rect {
                Some(clip) => body.and_then(|body| super::intersect_rects(body, page_rect(*clip))),
                None => body,
            }
        } else {
            viewport
        };
        let in_body = match &node.node_type {
            RenderNodeType::Body { .. } => true,
            RenderNodeType::MasterPage | RenderNodeType::Header | RenderNodeType::Footer
            | RenderNodeType::FootnoteArea | RenderNodeType::TextBox | RenderNodeType::Group(_) => return,
            _ => in_body,
        };
        if let RenderNodeType::Table(rendered) = &node.node_type {
            if !in_body { return; }
            if let Some((table, owner)) = self.resolve_table(rendered, enclosing) {
                let leading_title_rows = table.leading_header_rows();
                let continuation = page == 1 && table.repeat_header && owner.ancestors.is_empty()
                    && node.children.iter().any(|child| {
                        matches!(&child.node_type, RenderNodeType::TableCell(cell)
                            if child.visible && !child.editor_only
                            && !leading_title_rows.contains(&usize::from(cell.row)))
                    });
                for child in &node.children {
                    if let Some(mut cell) = project_cell(child, table, &owner) {
                        let model_cell = cell.model_cell;
                        if owner.ancestors.is_empty() && cell.rows.len() == 1 && cell.columns.len() == 1 {
                            let address = crate::TableAddress { anchor: owner.anchor, control: owner.control };
                            if !super::cell_geometry::is_direct_cell_owner_on_page(&self.core, address, table, model_cell, page) {
                                if continuation {
                                    cell.repeated_title = viewport.and_then(|viewport| self.repeated_title_run(child, address, table, &cell, viewport));
                                }
                                cell.text.clear();
                            }
                        }
                        cells.push(cell);
                        self.collect_table_cells(child, page, in_body, Some((&owner, model_cell)), viewport, cells);
                    }
                }
            }
            return;
        }
        for child in &node.children {
            self.collect_table_cells(child, page, in_body, enclosing, viewport, cells);
        }
    }

    fn repeated_title_run(
        &self, node: &RenderNode, address: crate::TableAddress,
        table: &Table, cell: &ProjectedTableCell, viewport: crate::Rect,
    ) -> Option<crate::Rect> {
        let RenderNodeType::TableCell(rendered) = &node.node_type else { return None; };
        if rendered.model_cell_index.map(|index| index as usize) != Some(cell.model_cell) { return None; }
        let model = table.cells.get(cell.model_cell)?;
        let [paragraph] = model.paragraphs.as_slice() else { return None; };
        if cell.page_fragment || !super::cell_geometry::is_repeating_heading(table, model)
            || !paragraph.controls.is_empty() || paragraph.text.starts_with(char::is_whitespace)
            || !super::cell_geometry::is_direct_cell_owner_on_page(&self.core, address, table, cell.model_cell, 0)
        { return None; }
        let line = only_visible_child(node)?;
        if !matches!(&line.node_type, RenderNodeType::TextLine(line) if line.caption_owner.is_none()) {
            return None;
        }
        let glyphs = only_visible_child(line)?;
        let RenderNodeType::TextRun(run) = &glyphs.node_type else { return None; };
        let [projected] = cell.text.as_slice() else { return None; };
        if run.text != paragraph.text || run.is_vertical || run.rotation != 0.0
            || run.display_text.as_deref().is_some_and(|display| display != run.text)
            || projected.paragraph != 0 || projected.characters.start != 0
        { return None; }
        let bounds = projected.bounds;
        if bounds.x < viewport.x || bounds.x >= viewport.x + viewport.width
            || bounds.y < viewport.y || bounds.y + bounds.height > viewport.y + viewport.height
        { return None; }
        Some(bounds)
    }

    fn resolve_table(
        &self, rendered: &::rhwp::renderer::render_tree::TableNode,
        enclosing: Option<(&ProjectedTableOwner, usize)>,
    ) -> Option<(&Table, ProjectedTableOwner)> {
        let section = rendered.section_index?;
        let control = rendered.control_index?;
        let (paragraph, steps) = match rendered.cell_context.as_ref() {
            Some(context) => {
                // A TableNode appends its own control with placeholder cell coordinates.
                let (current, ancestors) = context.path.split_last()?;
                let parent = ancestors.last()?;
                if context.in_textbox || current.control_index != control
                    || rendered.para_index != Some(parent.cell_para_index)
                {
                    return None;
                }
                (context.parent_para_index, ancestors)
            }
            None => (rendered.para_index?, &[][..]),
        };
        let ancestors = steps.iter().map(|step| TableOwnerStep {
            control: step.control_index, cell: step.cell_index, paragraph: step.cell_para_index,
        }).collect();
        let owner = ProjectedTableOwner { anchor: BodyParagraph { section, paragraph }, ancestors, control };
        if !matches_enclosing_owner(&owner, enclosing) { return None; }
        let mut source = self.core.document().sections.get(section)?.paragraphs.get(paragraph)?;
        for step in &owner.ancestors {
            source = table_at(source, step.control)?.cells.get(step.cell)?.paragraphs.get(step.paragraph)?;
        }
        Some((table_at(source, control)?, owner))
    }
}

fn caption_direction(direction: crate::NestedCaptionDirection) -> ::rhwp::model::shape::CaptionDirection {
    use crate::{NestedCaptionDirection, NestedVerticalCaption};
    use ::rhwp::model::shape::CaptionDirection;
    match direction {
        NestedCaptionDirection::Vertical(NestedVerticalCaption::Top) => CaptionDirection::Top,
        NestedCaptionDirection::Vertical(NestedVerticalCaption::Bottom) => CaptionDirection::Bottom,
        NestedCaptionDirection::Left => CaptionDirection::Left,
        NestedCaptionDirection::Right => CaptionDirection::Right,
    }
}

fn matches_enclosing_owner(
    owner: &ProjectedTableOwner, enclosing: Option<(&ProjectedTableOwner, usize)>,
) -> bool {
    match (owner.ancestors.split_last(), enclosing) {
        (None, None) => true,
        (Some((last, ancestors)), Some((parent, model_cell))) => {
            owner.anchor == parent.anchor && ancestors == parent.ancestors
                && last.control == parent.control && last.cell == model_cell
        }
        _ => false,
    }
}

fn table_at(paragraph: &Paragraph, control: usize) -> Option<&Table> {
    match paragraph.controls.get(control)? {
        Control::Table(table) => Some(table),
        _ => None,
    }
}

fn project_cell(node: &RenderNode, table: &Table, owner: &ProjectedTableOwner) -> Option<ProjectedTableCell> {
    let RenderNodeType::TableCell(rendered) = &node.node_type else { return None };
    if !node.visible || node.editor_only {
        return None;
    }
    let model_cell = match rendered.model_cell_index {
        Some(index) => index as usize,
        None => {
            let mut candidates = table.cells.iter().enumerate()
                .filter(|(_, cell)| cell.row == rendered.row && cell.col == rendered.col);
            let (index, _) = candidates.next()?;
            if candidates.next().is_some() {
                return None;
            }
            index
        }
    };
    let cell = table.cells.get(model_cell)?;
    if cell.row_span == 0 || cell.col_span == 0 {
        return None;
    }
    let rows = u32::from(cell.row)..u32::from(cell.row) + u32::from(cell.row_span);
    let columns = u32::from(cell.col)..u32::from(cell.col) + u32::from(cell.col_span);
    if !rows.contains(&u32::from(rendered.row)) || !columns.contains(&u32::from(rendered.col)) {
        return None;
    }
    if owner.ancestors.is_empty() && rows.len() == 1 && columns.len() == 1
        && (rendered.row_span != 1 || rendered.col_span != 1
            || table.cell_index_at(cell.row, cell.col) != Some(model_cell))
    {
        return None;
    }
    let mut text = Vec::new();
    for child in &node.children {
        collect_text(child, owner, model_cell, &cell.paragraphs, &mut text);
    }
    Some(ProjectedTableCell {
        owner: owner.clone(), model_cell, rows, columns, bounds: page_rect(node.bbox),
        page_fragment: rendered.page_fragment, text, repeated_title: None,
    })
}

fn collect_text(
    node: &RenderNode, owner: &ProjectedTableOwner, model_cell: usize,
    paragraphs: &[Paragraph], text: &mut Vec<ProjectedCellText>,
) {
    if !node.visible || node.editor_only || matches!(node.node_type,
        RenderNodeType::Table(_) | RenderNodeType::TextBox | RenderNodeType::Group(_))
    {
        return;
    }
    if let RenderNodeType::TextRun(run) = &node.node_type {
        let range = (|| {
            let context = run.cell_context.as_ref()?;
            let (last, ancestors) = context.path.split_last()?;
            if context.in_textbox || context.parent_para_index != owner.anchor.paragraph
                || run.section_index != Some(owner.anchor.section)
                || last.control_index != owner.control || last.cell_index != model_cell
                || !ancestors.iter().map(|step| TableOwnerStep {
                    control: step.control_index, cell: step.cell_index, paragraph: step.cell_para_index,
                }).eq(owner.ancestors.iter().copied())
            {
                return None;
            }
            let paragraph = paragraphs.get(last.cell_para_index)?;
            let start = run.char_start?;
            let len = run.text.chars().count();
            let end = start.checked_add(len)?;
            if len == 0 || start > paragraph.text.len()
                || !paragraph.text.chars().skip(start).take(len).eq(run.text.chars())
            {
                return None;
            }
            Some(ProjectedCellText {
                paragraph: last.cell_para_index, characters: start..end,
                byte_start: paragraph.text.char_indices().nth(start)?.0, bounds: page_rect(node.bbox),
            })
        })();
        text.extend(range);
        return;
    }
    for child in &node.children {
        collect_text(child, owner, model_cell, paragraphs, text);
    }
}

fn project_right_text_boxes(engine: &EngineDocument, root: &RenderNode) -> Vec<ProjectedRightTextBox> {
    let mut boxes = Vec::new();
    if !matches!(root.node_type, RenderNodeType::Page(_)) || !root.visible || root.editor_only {
        return Vec::new();
    }
    let paper = page_rect(root.bbox);
    for child in &root.children {
        // The renderer places paper-relative body shapes in the page's own z layer.
        let body_shape = matches!(child.node_type, RenderNodeType::Rectangle(_))
            && child.layer.is_some_and(|layer| !layer.master_page);
        collect_body_text_boxes(engine, child, paper, paper, body_shape, &mut boxes);
    }
    let mut seen = std::collections::HashSet::new();
    let mut ambiguous = std::collections::HashSet::new();
    let key = |owner: crate::BodyObjectAddress| (owner.anchor.section, owner.anchor.paragraph, owner.control);
    for &(owner, _) in &boxes {
        let address = key(owner);
        if !seen.insert(address) { ambiguous.insert(address); }
    }
    boxes.into_iter().filter_map(|(owner, bounds)| {
        let bounds = bounds?;
        (!ambiguous.contains(&key(owner))).then_some(ProjectedRightTextBox { owner, bounds })
    }).collect()
}

fn collect_body_text_boxes(
    engine: &EngineDocument, node: &RenderNode, paper: crate::Rect, clip: crate::Rect, in_body: bool,
    boxes: &mut Vec<(crate::BodyObjectAddress, Option<crate::Rect>)>,
) {
    if !node.visible || node.editor_only { return; }
    let clip = if let RenderNodeType::Body { clip_rect: Some(body_clip) } = &node.node_type {
        let Some(clip) = super::intersect_rects(clip, page_rect(*body_clip)) else { return; };
        clip
    } else {
        clip
    };
    let in_body = match &node.node_type {
        RenderNodeType::Body { .. } => true,
        RenderNodeType::MasterPage | RenderNodeType::Header | RenderNodeType::Footer
        | RenderNodeType::FootnoteArea | RenderNodeType::TextBox | RenderNodeType::Group(_)
        | RenderNodeType::Table(_) | RenderNodeType::TableCell(_) => return,
        RenderNodeType::TextLine(line) if line.caption_owner.is_some() => return,
        RenderNodeType::Rectangle(rectangle) => {
            if in_body {
                if let Some(box_info) = super::objects::preview_text_box(&engine.core, node, rectangle, clip) {
                    let bounds = text_box_right_overflow(engine, node, paper, &box_info);
                    boxes.push((box_info.owner, bounds));
                }
            }
            return;
        }
        _ => in_body,
    };
    for child in &node.children {
        collect_body_text_boxes(engine, child, paper, clip, in_body, boxes);
    }
}

fn text_box_right_overflow(
    engine: &EngineDocument, node: &RenderNode, paper: crate::Rect, box_info: &crate::PageTextBox,
) -> Option<crate::Rect> {
    if !box_info.restorable_selection { return None; }
    let owner = box_info.owner;
    let source = engine.body_text_box_text(owner, 0).ok()?;
    if source.is_empty() || source.starts_with(char::is_whitespace) { return None; }

    let story = only_visible_child(node)?;
    if !matches!(story.node_type, RenderNodeType::TextBox) { return None; }
    let line = only_visible_child(story)?;
    let RenderNodeType::TextLine(line_data) = &line.node_type else { return None; };
    if line_data.caption_owner.is_some() { return None; }
    let glyphs = only_visible_child(line)?;
    let RenderNodeType::TextRun(run) = &glyphs.node_type else { return None; };
    let context = run.cell_context.as_ref()?;
    let [step] = context.path.as_slice() else { return None; };
    if !context.in_textbox || context.parent_para_index != owner.anchor.paragraph
        || step.control_index != owner.control || step.cell_index != 0 || step.cell_para_index != 0
        || run.section_index != Some(owner.anchor.section) || run.para_index != Some(0)
        || run.char_start != Some(0) || run.text != source || run.is_vertical || run.rotation != 0.0
        || run.display_text.as_deref().is_some_and(|display| display != run.text)
    { return None; }

    let bounds = page_rect(glyphs.bbox);
    let frame = page_rect(node.bbox);
    let visible = super::intersect_rects(box_info.bounds, page_rect(story.bbox))?;
    let right = paper.x + paper.width;
    if ![bounds.x, bounds.y, bounds.width, bounds.height, frame.x, frame.width, right]
        .into_iter().all(f64::is_finite)
        || bounds.width <= 0.0 || bounds.height <= 0.0
        || bounds.x < visible.x || bounds.x >= visible.x + visible.width
        || bounds.y < visible.y || bounds.y >= visible.y + visible.height
        || frame.x + frame.width <= right + 0.01 || bounds.x + bounds.width <= right + 0.01
    { return None; }
    Some(bounds)
}

fn only_visible_child(node: &RenderNode) -> Option<&RenderNode> {
    let mut children = node.children.iter().filter(|child| child.visible && !child.editor_only);
    let child = children.next()?;
    children.next().is_none().then_some(child)
}

// A right caption can share model indices with header/footer content. The body
// branch, caption tag and cell context must agree before a run is actionable.
fn caption_run<'a>(
    node: &'a RenderNode, source: &str,
) -> Option<(&'a RenderNode, &'a ::rhwp::renderer::layout::CellContext)> {
    let child = only_visible_child(node)?;
    let RenderNodeType::TextRun(run) = &child.node_type else { return None; };
    let context = run.cell_context.as_ref()?;
    let step = context.path.last()?;
    if context.in_textbox || step.cell_index != super::objects::TABLE_CAPTION_CELL
        || step.cell_para_index != 0 || run.char_start != Some(0)
        || run.text.is_empty() || run.text != source || run.is_vertical
        || run.rotation != 0.0 || run.display_text.as_deref().is_some_and(|display| display != run.text)
    { return None; }
    Some((child, context))
}

fn split_top_caption_run<'a>(
    node: &'a RenderNode, source: &str,
) -> Option<(crate::Rect, &'a ::rhwp::renderer::layout::CellContext)> {
    let children: Vec<_> = node.children.iter().filter(|child| child.visible && !child.editor_only).collect();
    let [first, emoji, tail] = children.as_slice() else { return None; };
    let RenderNodeType::TextRun(first_run) = &first.node_type else { return None; };
    let context = first_run.cell_context.as_ref()?;
    let (leaf, owners) = context.path.split_last()?;
    if context.in_textbox || owners.is_empty() || owners.iter().any(|owner| owner.text_direction != 0)
        || leaf.text_direction != 0
        || leaf.cell_index != super::objects::TABLE_CAPTION_CELL || leaf.cell_para_index != 0
    { return None; }
    let mut bounds = page_rect(first.bbox);
    let mut end = bounds.x;
    let mut rest = source;
    let mut start = 0;
    for (index, child) in [first, emoji, tail].into_iter().enumerate() {
        let RenderNodeType::TextRun(run) = &child.node_type else { return None; };
        let rect = page_rect(child.bbox);
        let chars = run.text.chars().count();
        let alphabet = match index {
            0 => run.text.bytes().all(|c| c.is_ascii_alphanumeric() || c == b' '),
            1 => chars == 1 && run.text.chars().next().is_some_and(|ch| ('\u{1f300}'..='\u{1faff}').contains(&ch)),
            _ => run.text.bytes().all(|c| c.is_ascii_alphabetic()),
        };
        if chars == 0 || !alphabet || run.char_start != Some(start) || run.cell_context.as_ref() != Some(context)
            || run.is_vertical || run.rotation != 0.0 || run.display_text.as_deref().is_some_and(|text| text != run.text)
            || ![rect.x, rect.y, rect.width, rect.height].into_iter().all(f64::is_finite)
            || rect.width <= 0.0 || rect.height <= 0.0 || rect.y != bounds.y || rect.height != bounds.height
            || (rect.x - end).abs() > 0.000001
        { return None; }
        rest = rest.strip_prefix(&run.text)?;
        start += chars;
        end = rect.x + rect.width;
    }
    if !rest.is_empty() { return None; }
    bounds.width = end - bounds.x;
    Some((bounds, context))
}

fn full_flat_grid(table: &Table, owner: &ProjectedTableOwner, cells: &[ProjectedTableCell], clip: crate::Rect) -> bool {
    // Hangul 2024's Ctrl+N,T table (splits at a page edge, 제목 줄 자동 반복 with no title cell,
    // 12-13) is read as one that does not split while it lies whole on this page.
    if !super::table_rows::lays_out_unbroken_on_one_page(table) {
        return false;
    }
    let splits = table.page_break != ::rhwp::model::table::TablePageBreak::None;
    let mut seen = std::collections::HashSet::new();
    for cell in cells.iter().filter(|cell| &cell.owner == owner) {
        if cell.page_fragment || cell.rows.len() != 1 || cell.columns.len() != 1
            || !seen.insert(cell.model_cell)
        { return false; }
        // A cell cut at the page edge is not always marked as a fragment: in a table that
        // splits, every cell lies inside the visible body (or owner cell) and is drawn no
        // lower than it is stored.
        let bounds = cell.bounds;
        if splits && (bounds.x < clip.x - 0.02 || bounds.y < clip.y - 0.02
            || bounds.x + bounds.width > clip.x + clip.width + 0.02
            || bounds.y + bounds.height > clip.y + clip.height + 0.02
            || table.cells.get(cell.model_cell).is_none_or(|model| bounds.height + 0.02 < f64::from(model.height) / 75.0))
        { return false; }
    }
    seen.len() == table.cells.len() && !seen.is_empty()
}

fn collect_nested_right_captions(
    engine: &EngineDocument, node: &RenderNode, rendered: &::rhwp::renderer::render_tree::TableNode,
    paper: crate::Rect, clip: crate::Rect, cells: &[ProjectedTableCell], captions: &mut Vec<ProjectedRightCaption>,
    overflow_only: bool, end_edit: bool,
) {
    let Some((table, owner)) = engine.resolve_table(rendered, None) else { return; };
    collect_owner_cell_captions(engine, node, table, &owner, paper, clip, cells, captions, overflow_only, end_edit);
}

/// Captions of the tables placed directly in the cells of `table`. The read and edit projection
/// also descends into each nested full grid, clipped by every owner cell; the right overflow
/// projection stays at depth one.
fn collect_owner_cell_captions(
    engine: &EngineDocument, node: &RenderNode, table: &Table, owner: &ProjectedTableOwner,
    paper: crate::Rect, clip: crate::Rect, cells: &[ProjectedTableCell], captions: &mut Vec<ProjectedRightCaption>,
    overflow_only: bool, end_edit: bool,
) {
    if !full_flat_grid(table, owner, cells, clip) { return; }
    for parent in &node.children {
        let Some(cell) = project_cell(parent, table, owner) else { continue; };
        let Some(viewport) = super::intersect_rects(paper, cell.bounds) else { continue; };
        let Some(visible) = super::intersect_rects(viewport, clip) else { continue; };
        for line in &parent.children {
            if let Some(caption) = nested_caption(engine, line, parent, owner, cell.model_cell, visible, viewport, cells, overflow_only, end_edit) {
                captions.push(caption);
            }
        }
        if overflow_only { continue; }
        for child in parent.children.iter().filter(|child| child.visible && !child.editor_only) {
            let RenderNodeType::Table(rendered) = &child.node_type else { continue; };
            if let Some((nested, nested_owner)) = engine.resolve_table(rendered, Some((owner, cell.model_cell))) {
                collect_owner_cell_captions(engine, child, nested, &nested_owner, paper, visible, cells, captions, false, end_edit);
            }
        }
    }
}

fn nested_caption(
    engine: &EngineDocument, node: &RenderNode, parent: &RenderNode,
    parent_owner: &ProjectedTableOwner, model_cell: usize, visible: crate::Rect, viewport: crate::Rect,
    cells: &[ProjectedTableCell], overflow_only: bool, end_edit: bool,
) -> Option<ProjectedRightCaption> {
    use ::rhwp::model::shape::CaptionDirection;
    use ::rhwp::renderer::render_tree::CaptionControlKind;
    if !node.visible || node.editor_only { return None; }
    let RenderNodeType::TextLine(line) = &node.node_type else { return None; };
    let tag = line.caption_owner?;
    if tag.control_kind != CaptionControlKind::Table || tag.caption_ordinal != 0
        || tag.sec_idx != parent_owner.anchor.section
    { return None; }

    // The line and nested table are siblings of the same physical parent cell.
    // The leaf tag alone identifies only the local paragraph/control.
    let step = TableOwnerStep { control: parent_owner.control, cell: model_cell, paragraph: tag.para_idx };
    let mut ancestors = parent_owner.ancestors.clone();
    ancestors.push(step);
    let expected = ProjectedTableOwner {
        anchor: parent_owner.anchor, ancestors, control: tag.control_idx,
    };
    let mut tables = parent.children.iter().filter_map(|child| {
        if !child.visible || child.editor_only { return None; }
        let RenderNodeType::Table(table) = &child.node_type else { return None; };
        let (model, owner) = engine.resolve_table(table, Some((parent_owner, model_cell)))?;
        (owner == expected).then_some(model)
    });
    let table = tables.next()?;
    if tables.next().is_some() || !full_flat_grid(table, &expected, cells, visible)
        || table.cells.iter().flat_map(|cell| &cell.paragraphs)
            .flat_map(|paragraph| &paragraph.controls).any(|control| matches!(control, Control::Table(_)))
    { return None; }
    let caption = table.caption.as_ref()?;
    match caption.direction {
        CaptionDirection::Right => {}
        CaptionDirection::Left | CaptionDirection::Top | CaptionDirection::Bottom if !overflow_only => {}
        _ => return None,
    }
    let [paragraph] = caption.paragraphs.as_slice() else { return None; };
    if !paragraph.controls.is_empty() || paragraph.text.starts_with(char::is_whitespace) { return None; }
    let (bounds, context) = if end_edit {
        if caption.direction != CaptionDirection::Top || paragraph.line_segs.len() != 1
            || parent.children.iter().filter(|child| child.visible && !child.editor_only
                && matches!(&child.node_type, RenderNodeType::TextLine(line) if line.caption_owner == Some(tag))).count() != 1
        { return None; }
        split_top_caption_run(node, &paragraph.text)?
    } else {
        let (run, context) = caption_run(node, &paragraph.text)?;
        (page_rect(run.bbox), context)
    };
    // The run's cell path must spell the whole owner chain, then the caption's own table.
    let (leaf, steps) = context.path.split_last()?;
    if context.parent_para_index != parent_owner.anchor.paragraph
        || steps.len() != expected.ancestors.len()
        || !steps.iter().zip(&expected.ancestors).all(|(entry, step)| entry.control_index == step.control
            && entry.cell_index == step.cell && entry.cell_para_index == step.paragraph)
        || leaf.control_index != tag.control_idx
    { return None; }
    let right = viewport.x + viewport.width;
    if ![bounds.x, bounds.y, bounds.width, bounds.height].into_iter().all(f64::is_finite)
        || bounds.width <= 0.0 || bounds.height <= 0.0
        || bounds.x < visible.x || bounds.x >= visible.x + visible.width || bounds.y < visible.y
        || bounds.y + bounds.height > visible.y + visible.height
        || (overflow_only && bounds.x + bounds.width <= right + 0.01)
        || (!overflow_only && bounds.x + bounds.width > visible.x + visible.width + if end_edit { 0.000001 } else { 0.01 })
    { return None; }
    Some(ProjectedRightCaption { anchor: expected.anchor, ancestors: expected.ancestors, control: expected.control, bounds })
}

fn collect_right_captions(
    engine: &EngineDocument, node: &RenderNode, paper: crate::Rect, clip: crate::Rect, in_body: bool,
    cells: &[ProjectedTableCell], captions: &mut Vec<ProjectedRightCaption>,
) {
    collect_captions(engine, node, paper, clip, in_body, cells, captions, true);
}

fn collect_captions(
    engine: &EngineDocument, node: &RenderNode, paper: crate::Rect, clip: crate::Rect, in_body: bool,
    cells: &[ProjectedTableCell], captions: &mut Vec<ProjectedRightCaption>, overflow_only: bool,
) {
    collect_captions_with_mode(engine, node, paper, clip, in_body, cells, captions, overflow_only, false);
}

fn collect_captions_with_mode(
    engine: &EngineDocument, node: &RenderNode, paper: crate::Rect, clip: crate::Rect, in_body: bool,
    cells: &[ProjectedTableCell], captions: &mut Vec<ProjectedRightCaption>, overflow_only: bool, end_edit: bool,
) {
    use ::rhwp::model::shape::CaptionDirection;
    use ::rhwp::renderer::render_tree::CaptionControlKind;
    if !node.visible || node.editor_only { return; }
    let clip = if let RenderNodeType::Body { clip_rect: Some(body_clip) } = &node.node_type {
        let Some(clip) = super::intersect_rects(clip, page_rect(*body_clip)) else { return; };
        clip
    } else {
        clip
    };
    let in_body = match &node.node_type {
        RenderNodeType::Body { .. } => true,
        RenderNodeType::MasterPage | RenderNodeType::Header | RenderNodeType::Footer
        | RenderNodeType::FootnoteArea | RenderNodeType::TextBox | RenderNodeType::Group(_)
        | RenderNodeType::TableCell(_) => return,
        RenderNodeType::Table(rendered) => {
            if in_body {
                collect_nested_right_captions(engine, node, rendered, paper, clip, cells, captions, overflow_only, end_edit);
            }
            return;
        }
        _ => in_body,
    };
    if let RenderNodeType::TextLine(line) = &node.node_type {
        if !overflow_only || !in_body { return; }
        let candidate = (|| {
            let tag = line.caption_owner?;
            if tag.control_kind != CaptionControlKind::Table || tag.caption_ordinal != 0 { return None; }
            let anchor = BodyParagraph { section: tag.sec_idx, paragraph: tag.para_idx };
            let host = engine.core.document().sections.get(anchor.section)?.paragraphs.get(anchor.paragraph)?;
            let table = table_at(host, tag.control_idx)?;
            if table.cells.iter().any(|cell| cell.paragraphs.iter().any(|paragraph|
                paragraph.controls.iter().any(|control| matches!(control, Control::Table(_)))))
            {
                return None;
            }
            let caption = table.caption.as_ref()?;
            if caption.direction != CaptionDirection::Right { return None; }
            let [paragraph] = caption.paragraphs.as_slice() else { return None };
            if !paragraph.controls.is_empty() || paragraph.text.starts_with(char::is_whitespace) { return None; }

            let owner = ProjectedTableOwner { anchor, ancestors: Vec::new(), control: tag.control_idx };
            if !full_flat_grid(table, &owner, cells, clip) { return None; }
            let (child, context) = caption_run(node, &paragraph.text)?;
            let [step] = context.path.as_slice() else { return None; };
            if context.parent_para_index != anchor.paragraph
                || step.control_index != tag.control_idx
            { return None; }
            let bounds = page_rect(child.bbox);
            if ![paper.width, paper.height, bounds.x, bounds.y, bounds.width, bounds.height]
                .into_iter().all(f64::is_finite)
                || bounds.width <= 0.0 || bounds.height <= 0.0 || bounds.x < 0.0
                || bounds.x >= paper.width || bounds.y < 0.0 || bounds.y >= paper.height
                || bounds.x + bounds.width <= paper.width + 0.01
            { return None; }
            Some(ProjectedRightCaption { anchor, ancestors: Vec::new(), control: tag.control_idx, bounds })
        })();
        captions.extend(candidate);
        return;
    }
    for child in &node.children {
        collect_captions_with_mode(engine, child, paper, clip, in_body, cells, captions, overflow_only, end_edit);
    }
}

#[cfg(test)]
mod paper_boundary_tests {
    use super::*;
    use crate::DocumentFormat;
    use ::rhwp::model::shape::CaptionDirection;

    #[test]
    fn same_address_caption_is_refused_in_header_footer_and_cut_cell_projections() {
        let bytes = include_bytes!("../../../../apps/editor-native/tests/fixtures/object-stories.hwpx");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut seed = crate::open_document(bytes).unwrap();
            let table = seed.inner.core.document_mut().sections[0].paragraphs[1].controls.iter_mut()
                .find_map(|control| match control { Control::Table(table) => Some(table), _ => None }).unwrap();
            let caption = table.caption.as_mut().unwrap();
            caption.direction = CaptionDirection::Right;
            caption.spacing = 3500;
            caption.paragraphs.remove(0);
            let paragraph = &mut caption.paragraphs[0];
            paragraph.delete_text_at(0, paragraph.text.chars().count());
            paragraph.insert_text_at(0, "Caption proof");
            let document = crate::open_document(&seed.encode(format).unwrap()).unwrap();
            let page = document.project_table_cells(PageRange(0..1)).unwrap().remove(0);
            assert_eq!(page.right_captions.len(), 1, "{format:?}");
            let root = document.inner.core.build_page_render_tree(0).unwrap().root;
            let paper = page_rect(root.bbox);
            for as_footer in [false, true] {
                let mut outside = root.clone();
                assert!(replace_body_branch(&mut outside, as_footer));
                let mut warnings = Vec::new();
                collect_right_captions(&document.inner, &outside, paper, paper, false, &page.cells, &mut warnings);
                assert!(warnings.is_empty());
            }
            let mut fragments = page.cells.clone();
            for cell in &mut fragments { cell.page_fragment = true; }
            let mut warnings = Vec::new();
            collect_right_captions(&document.inner, &root, paper, paper, false, &fragments, &mut warnings);
            assert!(warnings.is_empty());
            println!("{format:?}: genuine body proof rejected with identical header/footer tags and cut cells");
        }
    }

    #[test]
    fn same_address_text_box_is_refused_in_header_footer_and_duplicate_body_projections() {
        use ::rhwp::model::shape::{HorzRelTo, ShapeObject};

        let bytes = include_bytes!("../../../../apps/editor-native/tests/fixtures/object-stories.hwpx");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut seed = crate::open_document(bytes).unwrap();
            let rectangle = seed.inner.core.document_mut().sections[0].paragraphs.iter_mut()
                .flat_map(|paragraph| &mut paragraph.controls)
                .find_map(|control| match control {
                    Control::Shape(shape) => match shape.as_mut() {
                        ShapeObject::Rectangle(rectangle) if rectangle.drawing.text_box.is_some() => Some(rectangle),
                        _ => None,
                    },
                    _ => None,
                }).unwrap();
            rectangle.common.treat_as_char = false;
            rectangle.common.allow_overlap = true;
            rectangle.common.horz_rel_to = HorzRelTo::Paper;
            rectangle.common.horizontal_offset = 56800;
            let paragraph = &mut rectangle.drawing.text_box.as_mut().unwrap().paragraphs[0];
            paragraph.delete_text_at(0, paragraph.text.chars().count());
            paragraph.insert_text_at(0, "Box proof");
            let document = crate::open_document(&seed.encode(format).unwrap()).unwrap();
            let root = document.inner.core.build_page_render_tree(0).unwrap().root;
            let original = project_right_text_boxes(&document.inner, &root);
            assert_eq!(original.len(), 1, "{format:?}");
            for as_footer in [false, true] {
                let mut outside = root.clone();
                let index = outside.children.iter().position(|child|
                    matches!(child.node_type, RenderNodeType::Rectangle(_))).unwrap();
                let paper_shape = outside.children.remove(index);
                let story = outside.children.iter_mut().find(|child|
                    matches!(child.node_type, RenderNodeType::Body { .. })).unwrap();
                story.node_type = if as_footer { RenderNodeType::Footer } else { RenderNodeType::Header };
                story.children.push(paper_shape);
                assert!(project_right_text_boxes(&document.inner, &outside).is_empty());
                outside.children.extend(root.children.clone());
                assert_eq!(project_right_text_boxes(&document.inner, &outside), original);
            }
            let mut duplicate = root.clone();
            duplicate.children.extend(root.children.clone());
            assert!(project_right_text_boxes(&document.inner, &duplicate).is_empty());
            let mut wrong_control = root.clone();
            assert!(change_text_box_run_control(&mut wrong_control));
            assert!(project_right_text_boxes(&document.inner, &wrong_control).is_empty());
            println!("{format:?}: header/footer, duplicate owner and mismatched control excluded");
        }
    }

    #[test]
    fn nested_caption_public_edit_probe() {
        use ::rhwp::model::{raw_provenance::record_digest, style::Alignment};
        let source = include_bytes!("../../../../apps/editor-native/tests/fixtures/g132-nested-span.hwpx");
        let stories = include_bytes!("../../../../apps/editor-native/tests/fixtures/object-stories.hwpx");
        let stories = crate::open_document(stories).unwrap();
        let mut caption = stories.inner.core.document().sections[0].paragraphs.iter()
            .flat_map(|p| &p.controls).find_map(|c| match c {
                Control::Table(t) => t.caption.clone(),
                _ => None,
            }).unwrap();
        caption.direction = CaptionDirection::Top;
        caption.spacing = 0;
        caption.paragraphs.remove(0);
        let paragraph = &mut caption.paragraphs[0];
        paragraph.delete_text_at(0, paragraph.text.chars().count());
        paragraph.insert_text_at(0, "Nested proof");
        paragraph.line_segs[0].vertical_pos = 0;
        let mut seed = crate::open_document(source).unwrap();
        let model = seed.inner.core.document_mut();
        model.doc_info.para_shapes[paragraph.para_shape_id as usize].alignment = Alignment::Center;
        let (host, outer) = model.sections[0].paragraphs.iter_mut().enumerate().find_map(|(host, p)|
            p.controls.iter_mut().position(|c| matches!(c, Control::Table(_))).map(|control| (host, control))).unwrap();
        let Control::Table(table) = &mut model.sections[0].paragraphs[host].controls[outer] else { unreachable!() };
        let (parent, inner) = table.cells[0].paragraphs.iter_mut().enumerate().find_map(|(parent, p)|
            p.controls.iter_mut().position(|c| matches!(c, Control::Table(_))).map(|control| (parent, control))).unwrap();
        let Control::Table(table) = &mut table.cells[0].paragraphs[parent].controls[inner] else { unreachable!() };
        table.caption = Some(caption);
        let path = [(outer, 0, parent), (inner, super::super::objects::TABLE_CAPTION_CELL, 0)];
        fn caption_at<'a>(doc: &'a crate::Document, host: usize, path: &[(usize, usize, usize); 2]) -> &'a Paragraph {
            let [(outer, cell, parent), (inner, _, _)] = *path;
            let Control::Table(table) = &doc.inner.core.document().sections[0].paragraphs[host].controls[outer] else { unreachable!() };
            let Control::Table(table) = &table.cells[cell].paragraphs[parent].controls[inner] else { unreachable!() };
            &table.caption.as_ref().unwrap().paragraphs[0]
        }
        fn projection(doc: &crate::Document) -> (Vec<ProjectedTableCell>, Vec<ProjectedRightCaption>) {
            let page = doc.project_table_cells(PageRange(0..1)).unwrap().remove(0);
            let tree = doc.inner.core.build_page_render_tree(0).unwrap();
            let paper = page_rect(tree.root.bbox);
            let mut captions = Vec::new();
            collect_captions(&doc.inner, &tree.root, paper, paper, false, &page.cells, &mut captions, false);
            (page.cells, captions)
        }
        for (format, direction) in [
            (DocumentFormat::Hwp, CaptionDirection::Top), (DocumentFormat::Hwpx, CaptionDirection::Top),
            (DocumentFormat::Hwp, CaptionDirection::Bottom), (DocumentFormat::Hwpx, CaptionDirection::Bottom),
            (DocumentFormat::Hwp, CaptionDirection::Left), (DocumentFormat::Hwpx, CaptionDirection::Left),
            (DocumentFormat::Hwp, CaptionDirection::Right), (DocumentFormat::Hwpx, CaptionDirection::Right),
        ] {
            let section = &mut seed.inner.core.document_mut().sections[0];
            let Control::Table(table) = &mut section.paragraphs[host].controls[outer] else { unreachable!() };
            let Control::Table(table) = &mut table.cells[0].paragraphs[parent].controls[inner] else { unreachable!() };
            table.caption.as_mut().unwrap().direction = direction;
            let shape = table.caption.as_ref().unwrap().paragraphs[0].para_shape_id as usize;
            let vertical = matches!(direction, CaptionDirection::Top | CaptionDirection::Bottom);
            seed.inner.core.document_mut().doc_info.para_shapes[shape].alignment =
                if vertical { Alignment::Center } else { Alignment::Left };
            use crate::{NestedCaptionDirection as Side, NestedVerticalCaption as Vertical};
            let (side, opposite) = match direction {
                CaptionDirection::Top => (Side::Vertical(Vertical::Top), Side::Vertical(Vertical::Bottom)),
                CaptionDirection::Bottom => (Side::Vertical(Vertical::Bottom), Side::Vertical(Vertical::Top)),
                CaptionDirection::Left => (Side::Left, Side::Right),
                CaptionDirection::Right => (Side::Right, Side::Left),
            };
            let replace = |doc: &mut crate::Document, page, address: &crate::NestedCellAddress, source: &str, replacement: &str|
                doc.replace_positioned_nested_caption(page, address, source, replacement, side);
            let input = seed.encode(format).unwrap();
            let mut doc = crate::open_document(&input).unwrap();
            let before = projection(&doc);
            assert_eq!(before.1.len(), 1, "{format:?}: original caption must be fully visible");
            let original = caption_at(&doc, host, &path).clone();
            let mut expected = original.clone();
            expected.text = "Nested porof".into();
            let checkpoint = doc.inner.checkpoint().unwrap();
            doc.inner.core.delete_text_in_cell_by_path(0, host, &path, 8, 2).unwrap();
            doc.inner.core.insert_text_in_cell_by_path(0, host, &path, 8, "or").unwrap();
            let actual = caption_at(&doc, host, &path);
            assert_eq!(actual.text, expected.text);
            let after = projection(&doc);
            let reopened = crate::open_document(&doc.encode(format).unwrap()).unwrap();
            let reopened_projection = projection(&reopened);
            println!("{format:?}: model={}, cells={}, caption {:?} -> {:?} -> {:?}, reopened model={}",
                record_digest(&expected) == record_digest(actual), before.0 == after.0,
                before.1.first().map(|c| c.bounds), after.1.first().map(|c| c.bounds),
                reopened_projection.1.first().map(|c| c.bounds),
                record_digest(&expected) == record_digest(caption_at(&reopened, host, &path)));
            doc.inner.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(record_digest(caption_at(&doc, host, &path)), record_digest(&original));
            let control = crate::open_document(&doc.encode(format).unwrap()).unwrap();
            println!("{format:?}: native restore layout={}, control reopen layout={}",
                before == projection(&doc), before == projection(&control));

            let mut model = doc.inner.core.document().clone();
            let section = &mut model.sections[0];
            let rebuildable = super::super::preservation::raw_section_can_rebuild(
                section, &super::super::preservation::copy_section_model(section));
            section.raw_stream = None;
            section.raw_provenance = None;
            let Control::Table(table) = &mut section.paragraphs[host].controls[outer] else { unreachable!() };
            let Control::Table(table) = &mut table.cells[0].paragraphs[parent].controls[inner] else { unreachable!() };
            table.caption.as_mut().unwrap().paragraphs[0] = expected.clone();
            doc.inner.core.set_document(model);
            let edited = projection(&doc);
            let reopened = crate::open_document(&doc.encode(format).unwrap()).unwrap();
            println!("{format:?}: typed model rebuildable={rebuildable}, live unchanged={}, reopened unchanged={}, reopened model={}",
                before == edited, before == projection(&reopened),
                record_digest(&expected) == record_digest(caption_at(&reopened, host, &path)));
            doc.inner.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(record_digest(caption_at(&doc, host, &path)), record_digest(&original));
            println!("{format:?}: typed restore layout={}", before == projection(&doc));

            let owner = &before.1[0];
            let outer_cell = before.0.iter().find(|cell| cell.owner.ancestors.is_empty()
                && cell.owner.control == outer && cell.model_cell == 0).unwrap();
            let inner_cell = before.0.iter().find(|cell| cell.owner.anchor == owner.anchor
                && cell.owner.ancestors == owner.ancestors && cell.owner.control == inner).unwrap();
            let address = crate::NestedCellAddress {
                anchor: owner.anchor,
                path: vec![
                    crate::CellPathStep { control: outer, row: outer_cell.rows.start as u16,
                        column: outer_cell.columns.start as u16, paragraph: parent },
                    crate::CellPathStep { control: inner, row: inner_cell.rows.start as u16,
                        column: inner_cell.columns.start as u16, paragraph: 0 },
                ],
            };
            if direction == CaptionDirection::Bottom {
                let baseline = crate::open_document(&input).unwrap();
                let canonical = baseline.encode(format).unwrap();
                let bounds = before.1[0].bounds;
                let mut overlaps = before.0.iter().filter_map(|cell| {
                    if cell.owner.ancestors.is_empty() && cell.owner.control == outer && cell.model_cell == 0 {
                        return None;
                    }
                    super::super::intersect_rects(cell.bounds, bounds).map(|overlap| (cell, overlap))
                });
                let (cell, overlap) = overlaps.next().expect("same-table edge rounding regression");
                assert!(super::lower_caption_touches_own_cell(owner, cell, overlap));
                let mut foreign = cell.clone();
                foreign.owner.control += 1;
                assert!(!super::lower_caption_touches_own_cell(owner, &foreign, overlap));
                let mut crossing = cell.clone();
                crossing.bounds.height += 0.25;
                let intersection = super::super::intersect_rects(crossing.bounds, bounds).unwrap();
                assert!(!super::lower_caption_touches_own_cell(owner, &crossing, intersection));
                let mut object = baseline.inner.core.build_page_render_tree(0).unwrap().root;
                object.node_type = RenderNodeType::TextBox;
                object.children.clear();
                assert!(super::lower_caption_intersects_object(&object, bounds));
                object.visible = false;
                assert!(!super::lower_caption_intersects_object(&object, bounds));

                // The zero-gap fixture also contains text extending into the
                // caption's rectangle. Keep that real intersection rejected.
                let mut blocked = crate::open_document(&input).unwrap();
                assert_eq!(blocked.change_nested_bottom_caption_end(0, &address, "Nested proof", "Nested proofx"),
                    Err(crate::EditDocumentError::UnsupportedContent));
                assert_eq!(blocked.encode(format).unwrap(), canonical);
                assert!(blocked.nested_bottom_caption_evidence(0, &address).is_err());

                let mut model = baseline.inner.core.document().clone();
                let section = &mut model.sections[0];
                section.raw_stream = None;
                section.raw_provenance = None;
                let Control::Table(table) = &mut section.paragraphs[host].controls[outer] else { unreachable!() };
                let Control::Table(table) = &mut table.cells[0].paragraphs[parent].controls[inner] else { unreachable!() };
                table.caption.as_mut().unwrap().spacing = 180;
                blocked.inner.core.set_document(model);
                let clear_input = blocked.encode(format).unwrap();
                let baseline = crate::open_document(&clear_input).unwrap();
                let canonical = baseline.encode(format).unwrap();
                let before = projection(&baseline);
                let [owner] = before.1.as_slice() else { panic!("expected one spaced bottom caption"); };
                let evidence = baseline.nested_bottom_caption_evidence(0, &address).unwrap();
                assert_eq!((evidence.format, evidence.text.as_str(), evidence.caption_spacing),
                    (format, "Nested proof", 180));
                assert_eq!(evidence.owner.ancestors.len(), 1);
                assert!(evidence.cells.len() > 1);
                assert!(baseline.nested_bottom_caption_evidence(1, &address).is_err());
                let twin = crate::open_document(&canonical).unwrap();
                assert_eq!(twin.nested_bottom_caption_evidence(0, &address), Ok(evidence.clone()));
                assert_eq!(baseline.encode(format).unwrap(), canonical);
                let mut shifted = crate::open_document(&canonical).unwrap();
                let mut model = shifted.inner.core.document().clone();
                model.sections[0].section_def.page_def.margin_left += 120;
                shifted.inner.core.set_document(model);
                let moved = shifted.nested_bottom_caption_evidence(0, &address).unwrap();
                assert_eq!(moved.owner, evidence.owner);
                assert_eq!(moved.text, evidence.text);
                assert_eq!(moved.resolved_format, evidence.resolved_format);
                assert_ne!(moved.run, evidence.run);
                assert_ne!(moved.cells, evidence.cells);
                let mut restyled = crate::open_document(&canonical).unwrap();
                let mut model = restyled.inner.core.document().clone();
                let section = &mut model.sections[0];
                let Control::Table(table) = &mut section.paragraphs[host].controls[outer] else { unreachable!() };
                let Control::Table(table) = &mut table.cells[0].paragraphs[parent].controls[inner] else { unreachable!() };
                let paragraph = &table.caption.as_ref().unwrap().paragraphs[0];
                model.doc_info.char_shapes[paragraph.char_shapes[0].char_shape_id as usize].text_color ^= 0x00ff00;
                restyled.inner.core.set_document(model);
                let styled = restyled.nested_bottom_caption_evidence(0, &address).unwrap();
                assert_eq!(styled.owner, evidence.owner);
                assert_eq!(styled.text, evidence.text);
                assert_ne!(styled.resolved_format, evidence.resolved_format);


                let bounds = owner.bounds;
                for replacement in ["Nested proofx", "Nested proo"] {
                    let mut trial = crate::open_document(&clear_input).unwrap();
                    let checkpoint = trial.inner.checkpoint().unwrap();
                    assert_eq!(replace(&mut trial, 0, &address, "Nested proof", replacement),
                        Err(crate::EditDocumentError::InvalidRange));
                    assert_eq!(trial.encode(format).unwrap(), canonical);
                    assert_eq!(trial.change_nested_bottom_caption_end(1, &address, "Nested proof", replacement),
                        Err(crate::EditDocumentError::InvalidRange));
                    assert_eq!(trial.encode(format).unwrap(), canonical);
                    assert_eq!(trial.change_nested_bottom_caption_end(0, &address, "Nested proof", replacement),
                        Ok(true), "{format:?}/{replacement}");
                    let output = crate::open_document(&trial.encode(format).unwrap()).unwrap();
                    assert_eq!(output.read_positioned_nested_caption(0, &address, side), Ok(replacement));
                    let after_evidence = output.nested_bottom_caption_evidence(0, &address).unwrap();
                    assert_eq!(after_evidence.text, replacement);
                    assert_eq!(after_evidence.owner, evidence.owner);
                    assert_eq!(after_evidence.resolved_format, evidence.resolved_format);
                    assert_eq!(after_evidence.cells, evidence.cells);
                    let (cells, captions) = projection(&output);
                    let [after] = captions.as_slice() else { panic!("expected one caption"); };
                    assert_eq!(cells, before.0);
                    assert_eq!((after.anchor, &after.ancestors, after.control),
                        (owner.anchor, &owner.ancestors, owner.control));
                    assert_eq!((after.bounds.y, after.bounds.height), (bounds.y, bounds.height));
                    let center = |rect: crate::Rect| rect.x + rect.width / 2.0;
                    assert!((center(after.bounds) - center(bounds)).abs() < 0.000001);
                    println!("{format:?} bottom {replacement:?}: {:?}", after.bounds);
                    trial.inner.restore_checkpoint(&checkpoint).unwrap();
                    assert_eq!(trial.encode(format).unwrap(), canonical);
                }
            }
            if direction == CaptionDirection::Top {
                let mutate = |doc: &mut crate::Document, change: fn(&mut Paragraph)| {
                    let mut model = doc.inner.core.document().clone();
                    let section = &mut model.sections[0];
                    let Control::Table(table) = &mut section.paragraphs[host].controls[outer] else { unreachable!() };
                    let Control::Table(table) = &mut table.cells[0].paragraphs[parent].controls[inner] else { unreachable!() };
                    change(&mut table.caption.as_mut().unwrap().paragraphs[0]);
                    section.raw_stream = None;
                    section.raw_provenance = None;
                    doc.inner.core.set_document(model);
                };
                let mut emoji = crate::open_document(&input).unwrap();
                mutate(&mut emoji, |p| { p.insert_text_at(7, "🍎"); });
                let baseline_bytes = emoji.encode(format).unwrap();
                let baseline = crate::open_document(&baseline_bytes).unwrap();
                let baseline_paragraph = caption_at(&baseline, host, &path);
                assert_eq!(baseline_paragraph.text, "Nested 🍎proof");
                assert_eq!(baseline_paragraph.line_segs.len(), 1);
                let before_read = baseline.encode(format).unwrap();
                let evidence = baseline.nested_top_caption_evidence(0, &address).unwrap();
                assert_eq!(evidence.owner, ProjectedTableOwner {
                    anchor: address.anchor, ancestors: vec![TableOwnerStep { control: outer, cell: 0, paragraph: parent }],
                    control: inner,
                });
                assert_eq!(evidence.text, baseline_paragraph.text);
                assert_eq!(baseline.encode(format).unwrap(), before_read);
                for variant in ["equivalent-id", "color", "width", "origin"] {
                    let mut candidate = crate::open_document(&baseline_bytes).unwrap();
                    let mut model = candidate.inner.core.document().clone();
                    let section = &mut model.sections[0];
                    section.raw_stream = None;
                    section.raw_provenance = None;
                    if variant == "origin" { section.section_def.page_def.margin_left += 120; }
                    let Control::Table(table) = &mut section.paragraphs[host].controls[outer] else { unreachable!() };
                    let Control::Table(table) = &mut table.cells[0].paragraphs[parent].controls[inner] else { unreachable!() };
                    let caption = table.caption.as_mut().unwrap();
                    if variant == "width" { caption.width += 120; }
                    if matches!(variant, "equivalent-id" | "color") {
                        let paragraph = &mut caption.paragraphs[0];
                        let id = paragraph.char_shapes[0].char_shape_id;
                        let mut shape = model.doc_info.char_shapes[id as usize].clone();
                        if variant == "color" { shape.text_color ^= 0x00ff00; }
                        shape.raw_data = None;
                        let new_id = model.doc_info.char_shapes.len() as u32;
                        model.doc_info.char_shapes.push(shape);
                        model.doc_info.raw_stream = None;
                        model.doc_info.raw_stream_dirty = true;
                        for shape in &mut paragraph.char_shapes { shape.char_shape_id = new_id; }
                        assert_ne!(id, new_id);
                    }
                    candidate.inner.core.set_document(model);
                    let observed = candidate.nested_top_caption_evidence(0, &address).unwrap();
                    assert_eq!((&observed.owner, &observed.text), (&evidence.owner, &evidence.text));
                    match variant {
                        "equivalent-id" => {
                            assert_eq!(observed, evidence);
                            let copy = crate::open_document(&candidate.encode(format).unwrap()).unwrap();
                            assert_eq!(copy.nested_top_caption_evidence(0, &address).unwrap(), evidence);
                        }
                        "color" => assert_ne!(observed.resolved_format, evidence.resolved_format),
                        "width" => assert_ne!(observed.caption_width, evidence.caption_width),
                        "origin" => assert_ne!(observed.runs, evidence.runs),
                        _ => unreachable!(),
                    }
                }
                let baseline_projection = projection(&baseline);
                let readable = baseline.read_positioned_nested_caption(0, &address, side);
                fn caption_runs(node: &RenderNode, runs: &mut Vec<(String, Option<usize>, Option<String>, crate::Rect)>) {
                    if matches!(&node.node_type, RenderNodeType::TextLine(line) if line.caption_owner.is_some()) {
                        for child in &node.children {
                            if let RenderNodeType::TextRun(run) = &child.node_type {
                                runs.push((run.text.clone(), run.char_start, run.display_text.clone(), page_rect(child.bbox)));
                            }
                        }
                    } else {
                        for child in &node.children { caption_runs(child, runs); }
                    }
                }
                let runs = |doc: &crate::Document| {
                    let tree = doc.inner.core.build_page_render_tree(0).unwrap();
                    let mut runs = Vec::new();
                    caption_runs(&tree.root, &mut runs);
                    runs
                };
                let old = runs(&baseline);
                let mut korean = crate::open_document(&input).unwrap();
                mutate(&mut korean, |p| {
                    p.delete_text_at(0, p.text.chars().count());
                    p.insert_text_at(0, "과일 표 🍎 설명서");
                });
                let korean_bytes = korean.encode(format).unwrap();
                let korean = crate::open_document(&korean_bytes).unwrap();
                let korean_runs = runs(&korean);
                let korean_page = |doc: &crate::Document, caption: &[(String, Option<usize>, Option<String>, crate::Rect)]| {
                    let mut page = doc.inner.layout(PageRange(0..1)).unwrap();
                    let mut font_runs = Vec::new();
                    page.pages[0].text.retain(|run| {
                        let owned = caption.iter().any(|(text, _, _, bounds)| *text == run.text && *bounds == run.bounds);
                        if owned {
                            font_runs.push((run.font_family.clone(), run.font_size, run.font_weight, run.font_slant));
                        }
                        !owned
                    });
                    (page, font_runs)
                };
                let before_page = korean_page(&korean, &korean_runs);
                let mut plain = crate::open_document(&input).unwrap();
                mutate(&mut plain, |paragraph| {
                    paragraph.delete_text_at(0, paragraph.text.chars().count());
                    paragraph.insert_text_at(0, "과일 표 설명서");
                });
                let bytes = plain.encode(format).unwrap();
                let mut plain = crate::open_document(&bytes).unwrap();
                let canonical = plain.encode(format).unwrap();
                let before_runs = runs(&plain);
                assert_eq!(before_runs.len(), 1, "{format:?}");
                let before_projection = korean_page(&plain, &before_runs);
                let checkpoint = plain.inner.checkpoint().unwrap();
                assert!(!crate::is_nested_hangul_caption_end_change("과일 표 설명서", "과일 표 설명서용"));
                assert_eq!(plain.change_nested_top_caption_hangul_end(0, &address, "과일 표 설명서", "과일 표 설명서😀"),
                    Err(crate::EditDocumentError::InvalidRange));
                assert_eq!(plain.encode(format).unwrap(), canonical);
                for replacement in ["과일 표 설명서용", "과일 표 설명"] {
                    assert_eq!(plain.change_nested_top_caption_hangul_end(0, &address, "과일 표 설명서", replacement), Ok(true), "{format:?}");
                    let after = crate::open_document(&plain.encode(format).unwrap()).unwrap();
                    assert_eq!(after.read_positioned_nested_caption(0, &address, side), Ok(replacement));
                    assert_eq!(before_projection, korean_page(&after, &runs(&after)));
                    plain.inner.restore_checkpoint(&checkpoint).unwrap();
                    assert_eq!(plain.encode(format).unwrap(), canonical);
                }
                assert_eq!(korean.read_positioned_nested_caption(0, &address, side), Ok("과일 표 🍎 설명서"));
                println!("{format:?} Korean original: {korean_runs:?}");
                assert_eq!(caption_at(&korean, host, &path).text, "과일 표 🍎 설명서");
                for (replacement, change) in [
                    ("과일 표 🍎 설명서용", (|p: &mut Paragraph| { p.insert_text_at(p.text.chars().count(), "용"); }) as fn(&mut Paragraph)),
                    ("과일 표 🍎 설명", (|p: &mut Paragraph| { p.delete_text_at(p.text.chars().count() - 1, 1); }) as fn(&mut Paragraph)),
                ] {
                    let mut candidate = crate::open_document(&korean_bytes).unwrap();
                    mutate(&mut candidate, change);
                    let reopened = crate::open_document(&candidate.encode(format).unwrap()).unwrap();
                    assert_eq!(caption_at(&reopened, host, &path).text, replacement);
                    let after_runs = runs(&reopened);
                    assert_eq!(before_page, korean_page(&reopened, &after_runs));
                    assert_eq!(projection(&korean).0, projection(&reopened).0);
                    assert!(!crate::is_nested_caption_end_change("과일 표 🍎 설명서", replacement));
                    let mut live = crate::open_document(&korean_bytes).unwrap();
                    let undo = live.inner.checkpoint().unwrap();
                    assert_eq!(live.change_nested_top_caption_end(0, &address, "과일 표 🍎 설명서", replacement),
                        Err(crate::EditDocumentError::InvalidRange));
                    assert_eq!(live.change_nested_top_caption_hangul_end(0, &address, "과일 표 🍎 설명서", replacement), Ok(true));
                    let saved = crate::open_document(&live.encode(format).unwrap()).unwrap();
                    assert_eq!(saved.read_positioned_nested_caption(0, &address, side), Ok(replacement));
                    live.inner.restore_checkpoint(&undo).unwrap();
                    assert_eq!(live.read_positioned_nested_caption(0, &address, side), Ok("과일 표 🍎 설명서"));
                    println!("{format:?} Korean {replacement}: {after_runs:?}; neighbor geometry exact={}; page and font runs exact={}",
                        projection(&korean).0 == projection(&reopened).0, before_page == korean_page(&reopened, &after_runs));
                }
                fn prove_line(node: &RenderNode, parent: Option<&RenderNode>, text: &str) -> Option<bool> {
                    if let RenderNodeType::TextLine(line) = &node.node_type {
                        if let Some(tag) = line.caption_owner {
                            let parent = parent?;
                            let RenderNodeType::TableCell(_) = parent.node_type else { return Some(false); };
                            let paper = page_rect(parent.bbox);
                            let mut fragments = node.children.iter().filter(|child| child.visible && !child.editor_only);
                            let leading = fragments.next()?;
                            let RenderNodeType::TextRun(first) = &leading.node_type else { return Some(false); };
                            let first_context = first.cell_context.as_ref()?;
                            let mut offset = 0;
                            let mut remaining = text;
                            let mut end = None;
                            for fragment in std::iter::once(leading).chain(fragments) {
                                let RenderNodeType::TextRun(run) = &fragment.node_type else { return Some(false); };
                                let bounds = page_rect(fragment.bbox);
                                let same = run.cell_context.as_ref() == Some(first_context);
                                let next = remaining.strip_prefix(&run.text);
                                println!("tag={tag:?} fragment={:?} context={:?} same_context={same} clip={paper:?}",
                                    run.text, run.cell_context);
                                if !same || run.char_start != Some(offset) || run.text.is_empty() || next.is_none()
                                    || bounds.y != leading.bbox.y || bounds.height != leading.bbox.height
                                    || ![bounds.x, bounds.y, bounds.width, bounds.height].iter().all(|v| v.is_finite())
                                    || bounds.x < paper.x || bounds.x + bounds.width > paper.x + paper.width + 0.01
                                    || bounds.y < paper.y || bounds.y + bounds.height > paper.y + paper.height
                                    || end.is_some_and(|x: f64| (x - bounds.x).abs() > 0.01)
                                {
                                    return Some(false);
                                }
                                remaining = next.unwrap();
                                offset += run.text.chars().count();
                                end = Some(bounds.x + bounds.width);
                            }
                            return Some(remaining.is_empty());
                        }
                    }
                    node.children.iter().find_map(|child| prove_line(child, Some(node), text))
                }
                let root = baseline.inner.core.build_page_render_tree(0).unwrap().root;
                let ownership = prove_line(&root, None, &baseline_paragraph.text);
                println!("{format:?}: split ownership={ownership:?}");
                assert_eq!(ownership, Some(true));
                assert_eq!(baseline.read_nested_top_caption_for_end_edit(0, &address), Ok("Nested 🍎proof"));
                assert_eq!(readable, Err(crate::EditDocumentError::UnsupportedContent));
                assert_eq!(old.iter().map(|r| r.1).collect::<Vec<_>>(), [Some(0), Some(7), Some(8)]);
                println!("{format:?} emoji baseline read={readable:?}, tagged runs={old:?}");
                let normalized_page = |doc: &crate::Document, caption: &[(String, Option<usize>, Option<String>, crate::Rect)]| {
                    let mut layout = doc.inner.layout(PageRange(0..1)).unwrap();
                    let text = &mut layout.pages[0].text;
                    let count = text.len();
                    text.retain(|run| !caption.iter().any(|(text, _, _, bounds)| run.text == *text && run.bounds == *bounds));
                    assert_eq!(count - text.len(), caption.len());
                    layout
                };
                for (name, replacement, change) in [
                    ("insert", "Nested 🍎proofx", (|p: &mut Paragraph| { p.insert_text_at(p.text.chars().count(), "x"); }) as fn(&mut Paragraph)),
                    ("delete", "Nested 🍎proo", (|p: &mut Paragraph| { p.delete_text_at(p.text.chars().count() - 1, 1); }) as fn(&mut Paragraph)),
                ] {
                    let mut candidate = crate::open_document(&baseline_bytes).unwrap();
                    assert_eq!(replace(&mut candidate, 0, &address, &baseline_paragraph.text, replacement),
                        Err(crate::EditDocumentError::InvalidRange));
                    assert_eq!(projection(&candidate), baseline_projection);
                    assert_eq!(record_digest(caption_at(&candidate, host, &path)), record_digest(baseline_paragraph));

                    mutate(&mut candidate, change);
                    let reopened = crate::open_document(&candidate.encode(format).unwrap()).unwrap();
                    let saved = caption_at(&reopened, host, &path);
                    assert_eq!(saved.text, replacement);
                    assert_eq!(saved.line_segs.len(), 1);
                    assert_eq!(saved.para_shape_id, baseline_paragraph.para_shape_id);
                    assert_eq!(record_digest(&saved.char_shapes), record_digest(&baseline_paragraph.char_shapes));
                    let after = runs(&reopened);
                    assert_eq!(runs(&candidate), after);
                    assert_eq!(after.iter().map(|r| r.0.as_str()).collect::<String>(), replacement);
                    assert_eq!(after[1].0, "🍎");
                    let center = |first: crate::Rect, last: crate::Rect| (first.x + last.x + last.width) / 2.0;
                    assert!((center(old[0].3, old[2].3) - center(after[0].3, after[2].3)).abs() < 0.000001);
                    println!("{format:?} {name}: tagged runs {after:?}, center unchanged");
                    assert_eq!(baseline_projection.0, projection(&reopened).0);
                    assert_eq!(normalized_page(&reopened, &after), normalized_page(&baseline, &old));
                    let mut live = crate::open_document(&baseline_bytes).unwrap();
                    let undo = live.inner.checkpoint().unwrap();
                    assert_eq!(live.change_nested_top_caption_end(0, &address, &baseline_paragraph.text, replacement),
                        Ok(true), "{format:?}/{name}");
                    let redo = live.inner.checkpoint().unwrap();
                    let saved = crate::open_document(&live.encode(format).unwrap()).unwrap();
                    assert_eq!(saved.read_nested_top_caption_for_end_edit(0, &address), Ok(replacement));
                    live.inner.restore_checkpoint(&undo).unwrap();
                    assert_eq!(live.read_nested_top_caption_for_end_edit(0, &address), Ok("Nested 🍎proof"));
                    live.inner.restore_checkpoint(&redo).unwrap();
                    assert_eq!(live.read_nested_top_caption_for_end_edit(0, &address), Ok(replacement));
                }
            }
            assert_eq!(doc.read_positioned_nested_caption(0, &address, side), Ok(original.text.as_str()));
            assert!(doc.read_positioned_nested_caption(0, &address, opposite).is_err());
            assert!(doc.replace_positioned_nested_caption(0, &address, &original.text, &expected.text, opposite).is_err());
            assert!(replace(&mut doc, 0, &address, "stale", &expected.text).is_err());
            assert!(replace(&mut doc, 0, &address, &original.text, "short").is_err());
            assert!(replace(&mut doc, 0, &address, &original.text, "Nested qroof").is_err());
            assert_eq!(projection(&doc), before);
            assert_eq!(replace(&mut doc, 0, &address, &original.text, &expected.text), Ok(true), "{format:?}");
            let redo = doc.inner.checkpoint().unwrap();
            assert_eq!(doc.read_nested_table_caption(0, &address), Ok(expected.text.as_str()));
            doc.inner.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(doc.read_nested_table_caption(0, &address), Ok(original.text.as_str()));
            doc.inner.restore_checkpoint(&redo).unwrap();
            assert_eq!(doc.read_nested_table_caption(0, &address), Ok(expected.text.as_str()));

            let mut protected = crate::open_document(&input).unwrap();
            let section = &mut protected.inner.core.document_mut().sections[0];
            let Control::Table(table) = &mut section.paragraphs[host].controls[outer] else { unreachable!() };
            table.common.locked = true;
            section.raw_stream = None;
            section.raw_provenance = None;
            let mut protected = crate::open_document(&protected.encode(format).unwrap()).unwrap();
            assert_eq!(replace(&mut protected, 0, &address, &original.text, &expected.text),
                Err(crate::EditDocumentError::UnsupportedContent));
            assert_eq!(caption_at(&protected, host, &path).text, original.text);

            if direction != CaptionDirection::Top {
                let mut twins = crate::open_document(&input).unwrap();
                let section = &mut twins.inner.core.document_mut().sections[0];
                let Control::Table(table) = &mut section.paragraphs[host].controls[outer] else { unreachable!() };
                table.cells[1].paragraphs = vec![table.cells[0].paragraphs[parent].clone()];
                section.raw_stream = None;
                section.raw_provenance = None;
                let mut twins = crate::open_document(&twins.encode(format).unwrap()).unwrap();
                let neighbor = [(outer, 1, 0), path[1]];
                assert_eq!(caption_at(&twins, host, &neighbor).text, original.text);
                assert_eq!(replace(&mut twins, 0, &address, &original.text, &expected.text), Ok(true), "{format:?}/twin");
                let reopened = crate::open_document(&twins.encode(format).unwrap()).unwrap();
                assert_eq!(caption_at(&reopened, host, &path).text, expected.text);
                assert_eq!(caption_at(&reopened, host, &neighbor).text, original.text);
            }
        }
    }

    #[test]
    fn nested_caption_uses_its_parent_cell_in_both_formats() {
        let source = include_bytes!("../../../../apps/editor-native/tests/fixtures/g132-nested-span.hwpx");
        let stories = include_bytes!("../../../../apps/editor-native/tests/fixtures/object-stories.hwpx");
        let stories = crate::open_document(stories).unwrap();
        let mut caption = stories.inner.core.document().sections[0].paragraphs.iter()
            .flat_map(|p| &p.controls).find_map(|c| match c {
                Control::Table(t) => t.caption.clone(),
                _ => None,
            }).unwrap();
        caption.direction = CaptionDirection::Right;
        caption.paragraphs.remove(0);
        let paragraph = &mut caption.paragraphs[0];
        paragraph.delete_text_at(0, paragraph.text.chars().count());
        paragraph.insert_text_at(0, "Nested proof");
        paragraph.line_segs[0].vertical_pos = 0;
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            for (direction, spacing, expected, readable, multiline) in [
                (CaptionDirection::Right, 0, 0, true, false),
                (CaptionDirection::Right, 5300, 1, false, false),
                (CaptionDirection::Right, 10500, 0, false, false),
                (CaptionDirection::Left, 0, 0, true, false),
                (CaptionDirection::Left, 0, 0, false, true),
                (CaptionDirection::Top, 0, 0, true, false),
                (CaptionDirection::Top, 0, 0, false, true),
                (CaptionDirection::Bottom, 0, 0, true, false),
                (CaptionDirection::Bottom, 0, 0, false, true),
            ] {
                let mut seed = crate::open_document(source).unwrap();
                let outer = seed.inner.core.document_mut().sections[0].paragraphs.iter_mut()
                    .flat_map(|p| &mut p.controls).find_map(|c| match c {
                        Control::Table(t) => Some(t),
                        _ => None,
                    }).unwrap();
                let nested = outer.cells[0].paragraphs.iter_mut()
                    .flat_map(|p| &mut p.controls).find_map(|c| match c {
                        Control::Table(t) => Some(t),
                        _ => None,
                    }).unwrap();
                nested.caption = Some(caption.clone());
                let nested_caption = nested.caption.as_mut().unwrap();
                nested_caption.spacing = spacing;
                nested_caption.direction = direction;
                if multiline {
                    nested_caption.paragraphs.push(nested_caption.paragraphs[0].clone());
                }
                let document = crate::open_document(&seed.encode(format).unwrap()).unwrap();
                let page = document.project_table_cells(PageRange(0..1)).unwrap().remove(0);
                assert_eq!(page.right_captions.len(), expected, "{format:?}/{spacing}: {:?}", page.right_captions);
                let inner = page.cells.iter().find(|cell| cell.owner.ancestors.len() == 1).unwrap();
                let parent = inner.owner.ancestors[0];
                let outer = page.cells.iter().find(|cell| cell.owner.anchor == inner.owner.anchor
                    && cell.owner.ancestors.is_empty() && cell.owner.control == parent.control
                    && cell.model_cell == parent.cell).unwrap();
                let address = crate::NestedCellAddress {
                    anchor: inner.owner.anchor,
                    path: vec![
                        crate::CellPathStep { control: parent.control, row: outer.rows.start as u16,
                            column: outer.columns.start as u16, paragraph: parent.paragraph },
                        crate::CellPathStep { control: inner.owner.control, row: inner.rows.start as u16,
                            column: inner.columns.start as u16, paragraph: 0 },
                    ],
                };
                let before = document.encode(format).unwrap();
                let read = document.read_nested_table_caption(0, &address);
                if readable {
                    assert_eq!(read, Ok("Nested proof"), "{format:?}/{direction:?}");
                    let reopened = crate::open_document(&before).unwrap();
                    assert_eq!(reopened.read_nested_table_caption(0, &address), read);
                    if direction != CaptionDirection::Right {
                        let root = document.inner.core.build_page_render_tree(0).unwrap().root;
                        let paper = page_rect(root.bbox);
                        let mut projections = Vec::new();
                        collect_captions(&document.inner, &root, paper, paper, false, &page.cells, &mut projections, false);
                        let [projection] = projections.as_slice() else { panic!("expected one caption"); };
                        let mut narrowed = paper;
                        narrowed.x = projection.bounds.x + projection.bounds.width / 2.0;
                        narrowed.width -= narrowed.x - paper.x;
                        let mut clipped = Vec::new();
                        collect_captions(&document.inner, &root, paper, narrowed, false, &page.cells, &mut clipped, false);
                        assert!(clipped.is_empty());
                        let mut foreign = root;
                        assert!(move_nested_caption_to_adjacent_cell(&mut foreign));
                        collect_captions(&document.inner, &foreign, paper, paper, false, &page.cells, &mut clipped, false);
                        assert!(clipped.is_empty());

                        // Give the neighboring table the same model caption. A
                        // selection in that table must not read this table's run.
                        let mut twin = crate::open_document(&before).unwrap();
                        let body = &mut twin.inner.core.document_mut().sections[address.anchor.section]
                            .paragraphs[address.anchor.paragraph];
                        let Control::Table(outer) = &mut body.controls[parent.control] else { panic!("outer table"); };
                        let source = outer.cells[parent.cell].paragraphs[parent.paragraph].clone();
                        outer.cells[parent.cell + 1].paragraphs = vec![source];
                        let twin = crate::open_document(&twin.encode(format).unwrap()).unwrap();
                        let twin_page = twin.project_table_cells(PageRange(0..1)).unwrap().remove(0);
                        assert!(twin_page.cells.iter().any(|cell| cell.owner.ancestors.first()
                            .is_some_and(|owner| owner.cell == parent.cell + 1)));
                        assert_eq!(twin.read_nested_table_caption(0, &address), read);
                        let root = twin.inner.core.build_page_render_tree(0).unwrap().root;
                        let mut foreign = root;
                        assert!(move_nested_caption_to_adjacent_cell(&mut foreign));
                        let mut collected = Vec::new();
                        collect_captions(&twin.inner, &foreign, paper, paper, false, &twin_page.cells, &mut collected, false);
                        assert!(!collected.iter().any(|caption| caption.ancestors == [parent]));
                        assert!(collected.len() <= 1, "the moved run cannot claim the neighbor's table");
                    }
                } else {
                    assert!(read.is_err(), "{format:?}/{spacing}: {read:?}");
                }
                let mut wrong_parent = address.clone();
                wrong_parent.path[0].column += 1;
                assert!(document.read_nested_table_caption(0, &wrong_parent).is_err());
                assert!(document.read_nested_table_caption(1, &address).is_err());
                assert_eq!(document.encode(format).unwrap(), before);
                if let [issue] = page.right_captions.as_slice() {
                    assert_eq!(issue.ancestors.len(), 1);
                    assert_eq!(issue.ancestors[0].cell, 0);
                    let root = document.inner.core.build_page_render_tree(0).unwrap().root;
                    let paper = page_rect(root.bbox);
                    for as_footer in [false, true] {
                        let mut foreign = root.clone();
                        assert!(replace_body_branch(&mut foreign, as_footer));
                        let mut warnings = Vec::new();
                        collect_right_captions(&document.inner, &foreign, paper, paper, false, &page.cells, &mut warnings);
                        assert!(warnings.is_empty());
                    }
                    let mut changed = root.clone();
                    assert!(move_nested_caption_to_adjacent_cell(&mut changed));
                    let mut warnings = Vec::new();
                    collect_right_captions(&document.inner, &changed, paper, paper, false, &page.cells, &mut warnings);
                    assert!(warnings.is_empty());
                    let mut fragments = page.cells.clone();
                    for cell in &mut fragments { cell.page_fragment = true; }
                    collect_right_captions(&document.inner, &root, paper, paper, false, &fragments, &mut warnings);
                    assert!(warnings.is_empty());
                    println!("{format:?}: {:?}; header/footer, other parent and page fragments rejected", issue.bounds);
                }
            }
        }
    }

    /// Right captions in and of Hangul 2024's Ctrl+N,T table, which splits at a page edge with
    /// 제목 줄 자동 반복 and no title cell (12-13), project as in the table set not to split: a
    /// nested caption running past the paper, a readable nested caption and a body table's own
    /// caption past the paper, in both formats.
    #[test]
    fn right_captions_project_in_tables_split_like_hanguls() {
        let source = include_bytes!("../../../../apps/editor-native/tests/fixtures/g132-nested-span.hwpx");
        let stories = crate::open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/object-stories.hwpx")).unwrap();
        let mut caption = stories.inner.core.document().sections[0].paragraphs.iter()
            .flat_map(|p| &p.controls).find_map(|c| match c {
                Control::Table(t) => t.caption.clone(),
                _ => None,
            }).unwrap();
        caption.direction = CaptionDirection::Right;
        caption.paragraphs.remove(0);
        let paragraph = &mut caption.paragraphs[0];
        paragraph.delete_text_at(0, paragraph.text.chars().count());
        paragraph.insert_text_at(0, "Nested proof");
        paragraph.line_segs[0].vertical_pos = 0;
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut own_found = Vec::new();
            for (spacing, body_caption) in [(5300, false), (0, false), (2_000, true), (4_000, true), (6_000, true), (8_000, true), (12_000, true)] {
                let run = |hangul: bool| {
                    let mut seed = crate::open_document(source).unwrap();
                    let section = &mut seed.inner.core.document_mut().sections[0];
                    section.raw_stream = None;
                    let mut tables = section.paragraphs.iter_mut().flat_map(|p| &mut p.controls).filter_map(|c| match c {
                        Control::Table(t) => Some(t),
                        _ => None,
                    });
                    let outer = tables.next().unwrap();
                    let nested = outer.cells[0].paragraphs.iter_mut()
                        .flat_map(|p| &mut p.controls).find_map(|c| match c {
                            Control::Table(t) => Some(t),
                            _ => None,
                        }).unwrap();
                    if !body_caption {
                        let mut own = caption.clone();
                        own.spacing = spacing;
                        nested.caption = Some(own);
                    }
                    if hangul {
                        super::super::table_creation::split_at_page_edge_like_hangul(outer);
                    }
                    let neighbor = tables.next().unwrap();
                    if body_caption {
                        let mut own = caption.clone();
                        own.spacing = spacing;
                        neighbor.caption = Some(own);
                    }
                    if hangul {
                        super::super::table_creation::split_at_page_edge_like_hangul(neighbor);
                    }
                    let document = crate::open_document(&seed.encode(format).unwrap()).unwrap();
                    let page = document.project_table_cells(PageRange(0..1)).unwrap().remove(0);
                    let inner = page.cells.iter().find(|cell| cell.owner.ancestors.len() == 1).unwrap();
                    let parent = inner.owner.ancestors[0];
                    let outer = page.cells.iter().find(|cell| cell.owner.anchor == inner.owner.anchor
                        && cell.owner.ancestors.is_empty() && cell.owner.control == parent.control
                        && cell.model_cell == parent.cell).unwrap();
                    let address = crate::NestedCellAddress {
                        anchor: inner.owner.anchor,
                        path: vec![
                            crate::CellPathStep { control: parent.control, row: outer.rows.start as u16,
                                column: outer.columns.start as u16, paragraph: parent.paragraph },
                            crate::CellPathStep { control: inner.owner.control, row: inner.rows.start as u16,
                                column: inner.columns.start as u16, paragraph: 0 },
                        ],
                    };
                    let read = document.read_nested_table_caption(0, &address).map(str::to_owned);
                    let settings: Vec<_> = document.inner.core.document().sections[0].paragraphs.iter()
                        .flat_map(|p| &p.controls).filter_map(|c| match c {
                            Control::Table(t) => Some((t.page_break, t.repeat_header)),
                            _ => None,
                        }).collect();
                    (page, read, settings)
                };
                let (page, read, settings) = run(true);
                let (plain_page, plain_read, _) = run(false);
                let label = format!("{format:?}/{spacing}/{body_caption}");
                assert_eq!(page, plain_page, "{label}");
                assert_eq!(read, plain_read, "{label}");
                let split = (::rhwp::model::table::TablePageBreak::RowBreak, true);
                assert_eq!(settings.first(), Some(&split), "{label}: {settings:?}");
                assert_eq!(settings.last(), Some(&split), "{label}: {settings:?}");
                let (nested, own): (Vec<_>, Vec<_>) = page.right_captions.iter().partition(|issue| !issue.ancestors.is_empty());
                match (spacing, body_caption) {
                    (5300, _) => assert_eq!((nested.len(), own.len()), (1, 0), "{label}: {:?}", page.right_captions),
                    (_, false) => {
                        assert!(page.right_captions.is_empty(), "{label}: {:?}", page.right_captions);
                        assert_eq!(read.as_deref(), Ok("Nested proof"), "{label}");
                    }
                    _ => {
                        assert!(nested.is_empty() && own.len() <= 1, "{label}: {:?}", page.right_captions);
                        own_found.extend(own.first().map(|_| spacing));
                    }
                }
            }
            println!("{format:?}: body caption past the paper at spacings {own_found:?}");
            assert!(!own_found.is_empty(), "{format:?}: no body caption ran past the paper");
        }
    }

    #[test]
    fn repeated_title_source_and_second_page_are_distinct() {
        mod fixture {
            use crate as engine;
            include!("../../../../apps/editor-native/tests/support/repeated_title_audit_fixture.rs");
        }
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = fixture::repeated_title_seed(format, true, true);
            let document = crate::open_document(&bytes).unwrap();
            let projected = document.project_table_cells(PageRange(0..2)).unwrap();
            let first = projected[0].cells.iter().find(|cell| cell.rows.start == 0).unwrap();
            let second = projected[1].cells.iter().find(|cell| cell.repeated_title.is_some()).unwrap_or_else(|| panic!("{format:?}: {:?}", projected[1]));
            assert_eq!(first.owner, second.owner);
            assert_eq!(first.model_cell, second.model_cell);
            assert!(first.repeated_title.is_none() && !first.text.is_empty() && second.text.is_empty());
            let address = crate::CellParagraph {
                table: crate::TableAddress { anchor: first.owner.anchor, control: first.owner.control },
                row: 0, column: 0, paragraph: 0,
            };
            let caret = document.cell_caret_rect(crate::CellTextPosition { paragraph: address, byte: 0 }).unwrap();
            assert_eq!(caret.page_index, 0);
            let root = document.inner.core.build_page_render_tree(1).unwrap().root;
            let paper = page_rect(root.bbox);
            for as_footer in [false, true] {
                let mut foreign = root.clone();
                assert!(replace_body_branch(&mut foreign, as_footer));
                let mut cells = Vec::new();
                document.inner.collect_table_cells(&foreign, 1, false, None, Some(paper), &mut cells);
                assert!(cells.iter().all(|cell| cell.repeated_title.is_none()));
            }
            let mut cut = root.clone();
            assert!(mark_title_rows_cut(&mut cut));
            let mut cells = Vec::new();
            document.inner.collect_table_cells(&cut, 1, false, None, Some(paper), &mut cells);
            assert!(cells.iter().all(|cell| cell.repeated_title.is_none()));
            println!("{format:?}: source {:?}, repeated {:?}, title {:?}", first.bounds, second.bounds, second.repeated_title);
        }
    }

    fn mark_title_rows_cut(node: &mut RenderNode) -> bool {
        if let RenderNodeType::TableCell(cell) = &mut node.node_type {
            if cell.row == 0 {
                cell.page_fragment = true;
                return true;
            }
        }
        node.children.iter_mut().any(mark_title_rows_cut)
    }

    fn move_nested_caption_to_adjacent_cell(node: &mut RenderNode) -> bool {
        if matches!(node.node_type, RenderNodeType::Table(_)) {
            let mut cells = node.children.iter_mut().filter(|child| matches!(child.node_type, RenderNodeType::TableCell(_)));
            if let (Some(parent), Some(neighbor)) = (cells.next(), cells.next()) {
                if let Some(index) = parent.children.iter().position(|child|
                    matches!(&child.node_type, RenderNodeType::TextLine(line) if line.caption_owner.is_some()))
                {
                    neighbor.children.push(parent.children.remove(index));
                    return true;
                }
            }
        }
        node.children.iter_mut().any(move_nested_caption_to_adjacent_cell)
    }

    fn change_text_box_run_control(node: &mut RenderNode) -> bool {
        if let RenderNodeType::TextRun(run) = &mut node.node_type {
            if let Some(context) = run.cell_context.as_mut().filter(|context| context.in_textbox) {
                context.path[0].control_index += 1;
                return true;
            }
        }
        node.children.iter_mut().any(change_text_box_run_control)
    }

    fn replace_body_branch(node: &mut RenderNode, as_footer: bool) -> bool {
        if matches!(node.node_type, RenderNodeType::Body { .. }) {
            node.node_type = if as_footer { RenderNodeType::Footer } else { RenderNodeType::Header };
            return true;
        }
        node.children.iter_mut().any(|child| replace_body_branch(child, as_footer))
    }
}
