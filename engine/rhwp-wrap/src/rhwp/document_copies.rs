//! Copies of a document for files of another kind: the whole of it, a block (블록 저장), or one laid
//! out for a phone (모바일 최적화 문서로 저장하기). The document itself is never changed.
use ::rhwp::model::{
    control::Control,
    document::Document as EngineModel,
    page::ColumnDef,
    paragraph::{CharShapeRef, ColumnBreakType, Paragraph},
    shape::{CommonObjAttr, HorzAlign, HorzRelTo, ShapeObject, TextWrap},
    table::Table,
};
use ::rhwp::DocumentCore;

use super::EngineDocument;
use crate::{BodyObjectAddress, CellParagraph, DocumentFormat, TableAddress, TextPosition};

/// What a copy holds of its document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CopyPart {
    Whole,
    /// The body from one position to another.
    Text { from: TextPosition, to: TextPosition },
    /// Part of one paragraph of a table cell, in bytes.
    CellText { paragraph: CellParagraph, bytes: std::ops::Range<usize> },
    /// A block of cells, first and last row and column.
    Cells { table: TableAddress, rows: (u16, u16), columns: (u16, u16) },
    /// One table, picture or drawing object.
    Object(BodyObjectAddress),
    /// A clipboard piece without its first paragraph, which only holds the section's settings.
    Piece,
    /// The whole document on paper of this width and height with this margin, in HWPUNIT, in one
    /// column, wide tables and pictures drawn in to fit.
    Phone { width: u32, height: u32, margin: u32 },
}

impl EngineDocument {
    /// The document as an HWPX file, also when HWPX cannot hold all of it.
    pub(crate) fn conversion_hwpx(&self) -> Option<Vec<u8>> {
        self.core.export_hwpx_native_with_report().ok().map(|document| document.into_bytes())
    }
}

/// `part` of the document in `bytes` (HWP, HWPX, HWPML or Hangul 97) as a file of its own.
pub fn document_copy(bytes: &[u8], part: &CopyPart, format: DocumentFormat) -> Option<Vec<u8>> {
    let core = DocumentCore::from_bytes(bytes).ok()?;
    let header = &core.document().header;
    if header.encrypted || header.distribution {
        return None;
    }
    let hwpx = if *part == CopyPart::Whole {
        core.export_hwpx_native_with_report().ok()?.into_bytes()
    } else {
        let mut model = core.document().clone();
        apply(&mut model, part)?;
        prepare(&mut model);
        ::rhwp::serializer::serialize_hwpx(&model).ok()?
    };
    if format == DocumentFormat::Hwpx && *part == CopyPart::Whole {
        return Some(hwpx);
    }
    // Opened again, the copy's lines are laid out anew.
    let copy = EngineDocument::open(&hwpx).ok()?;
    match format {
        DocumentFormat::Hwpx => copy.conversion_hwpx(),
        DocumentFormat::Hwp => copy.core.export_hwp_with_adapter_snapshot_with_report().ok().map(|document| document.into_bytes()),
    }
}

fn apply(model: &mut EngineModel, part: &CopyPart) -> Option<()> {
    match part {
        CopyPart::Whole => {}
        CopyPart::Piece => {
            let section = model.sections.first_mut()?;
            if section.paragraphs.len() < 2 {
                return None;
            }
            let lead = section_lead(section.paragraphs.first()?);
            section.paragraphs.remove(0);
            let start = section.paragraphs.first_mut()?;
            lead_with(start, lead);
            (start.column_type, start.raw_break_type) = (ColumnBreakType::None, 0);
        }
        CopyPart::Text { from, to } => keep_text(model, *from, *to)?,
        CopyPart::CellText { paragraph, bytes } => {
            let table = table_at(model, paragraph.table)?;
            let cell = table.cells.iter().find(|cell| covers(cell.row, cell.row_span, paragraph.row) && covers(cell.col, cell.col_span, paragraph.column))?;
            let mut kept = cell.paragraphs.get(paragraph.paragraph)?.clone();
            cut(&mut kept, Some(bytes.start), Some(bytes.end))?;
            keep_one(model, paragraph.table.anchor.section, kept)?;
        }
        CopyPart::Cells { table: address, rows, columns } => {
            let mut table = table_at(model, *address)?.clone();
            keep_cells(&mut table, *rows, *columns)?;
            let holder = holder_of(model, address.anchor.section, address.anchor.paragraph, Control::Table(Box::new(table)))?;
            keep_one(model, address.anchor.section, holder)?;
        }
        CopyPart::Object(address) => {
            let control = model.sections.get(address.anchor.section)?.paragraphs.get(address.anchor.paragraph)?.controls.get(address.control)?.clone();
            if !matches!(control, Control::Table(_) | Control::Picture(_) | Control::Shape(_) | Control::Equation(_)) {
                return None;
            }
            let holder = holder_of(model, address.anchor.section, address.anchor.paragraph, control)?;
            keep_one(model, address.anchor.section, holder)?;
        }
        CopyPart::Phone { width, height, margin } => phone(model, *width, *height, *margin),
    }
    Some(())
}

fn covers(first: u16, span: u16, wanted: u16) -> bool {
    (first..first.saturating_add(span.max(1))).contains(&wanted)
}

fn table_at(model: &EngineModel, address: TableAddress) -> Option<&Table> {
    match model.sections.get(address.anchor.section)?.paragraphs.get(address.anchor.paragraph)?.controls.get(address.control)? {
        Control::Table(table) => Some(table),
        _ => None,
    }
}

/// The character a byte of the paragraph's text is.
fn character(paragraph: &Paragraph, byte: usize) -> Option<usize> {
    paragraph.text.get(..byte).map(|before| before.chars().count())
}

/// Keeps the paragraph's bytes `from`..`to`; none means its own end.
fn cut(paragraph: &mut Paragraph, from: Option<usize>, to: Option<usize>) -> Option<()> {
    let from = match from {
        Some(byte) => character(paragraph, byte)?,
        None => 0,
    };
    let to = match to {
        Some(byte) => Some(character(paragraph, byte)?),
        None => None,
    };
    let whole = paragraph.text.chars().count();
    if let Some(to) = to.filter(|to| *to < whole) {
        paragraph.split_at(to);
    }
    if from > 0 {
        let rest = paragraph.split_at(from);
        // A heading cut from the middle keeps the paragraph's look but not its place in the file.
        let (shape, style) = (paragraph.para_shape_id, paragraph.style_id);
        *paragraph = rest;
        (paragraph.para_shape_id, paragraph.style_id) = (shape, style);
    }
    Some(())
}

/// The controls that set up a section, which its first paragraph starts with.
fn section_lead(paragraph: &Paragraph) -> Vec<Control> {
    paragraph.controls.iter().filter(|control| matches!(control, Control::SectionDef(_) | Control::ColumnDef(_))).cloned().collect()
}

/// Puts the section's own controls before everything in `paragraph`.
fn lead_with(paragraph: &mut Paragraph, lead: Vec<Control>) {
    if lead.is_empty() || paragraph.controls.iter().any(|control| matches!(control, Control::SectionDef(_))) {
        return;
    }
    // Each takes eight units of the paragraph's stream.
    let count = lead.len();
    let shift = count as u32 * 8;
    for offset in &mut paragraph.char_offsets {
        *offset += shift;
    }
    for shape in paragraph.char_shapes.iter_mut().filter(|shape| shape.start_pos > 0) {
        shape.start_pos += shift;
    }
    for tag in &mut paragraph.range_tags {
        tag.start += shift;
        tag.end += shift;
    }
    for mark in &mut paragraph.markpen_marks {
        if let Some(position) = &mut mark.utf16_pos {
            *position += shift;
        }
    }
    for field in &mut paragraph.field_ranges {
        field.control_idx += count;
    }
    paragraph.char_count += shift;
    paragraph.control_mask |= 1 << 2;
    paragraph.align_ctrl_data_records();
    paragraph.ctrl_data_records.splice(0..0, std::iter::repeat(None).take(count));
    paragraph.controls.splice(0..0, lead);
}

fn keep_text(model: &mut EngineModel, from: TextPosition, to: TextPosition) -> Option<()> {
    let (first, last) = (from.paragraph, to.paragraph);
    if (first.section, first.paragraph, from.byte) >= (last.section, last.paragraph, to.byte) || last.section >= model.sections.len() {
        return None;
    }
    if last.paragraph >= model.sections[last.section].paragraphs.len() || first.paragraph >= model.sections[first.section].paragraphs.len() {
        return None;
    }
    model.sections.truncate(last.section + 1);
    model.sections[last.section].paragraphs.truncate(last.paragraph + 1);
    cut(model.sections[last.section].paragraphs.last_mut()?, None, Some(to.byte))?;
    let section = &mut model.sections[first.section];
    let lead = section_lead(section.paragraphs.first()?);
    section.paragraphs.drain(..first.paragraph);
    let start = section.paragraphs.first_mut()?;
    cut(start, Some(from.byte), None)?;
    lead_with(start, lead);
    (start.column_type, start.raw_break_type) = (ColumnBreakType::None, 0);
    model.sections.drain(..first.section);
    Some(())
}

/// An empty paragraph like paragraph `index` that holds only `control`.
fn holder_of(model: &EngineModel, section: usize, index: usize, control: Control) -> Option<Paragraph> {
    let source = model.sections.get(section)?.paragraphs.get(index)?;
    let mut holder = Paragraph::default();
    holder.char_count = 9;
    holder.control_mask = 1 << 11;
    holder.para_shape_id = source.para_shape_id;
    holder.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: source.char_shapes.first().map_or(0, |shape| shape.char_shape_id) }];
    holder.controls = vec![control];
    holder.ctrl_data_records = vec![None];
    holder.has_para_text = true;
    Some(holder)
}

/// Leaves `paragraph` alone in its section, and the section alone in the document.
fn keep_one(model: &mut EngineModel, section: usize, mut paragraph: Paragraph) -> Option<()> {
    let mut kept = model.sections.get(section)?.clone();
    lead_with(&mut paragraph, section_lead(kept.paragraphs.first()?));
    (paragraph.column_type, paragraph.raw_break_type) = (ColumnBreakType::None, 0);
    kept.paragraphs = vec![paragraph];
    model.sections = vec![kept];
    Some(())
}

fn keep_cells(table: &mut Table, rows: (u16, u16), columns: (u16, u16)) -> Option<()> {
    let (widths, heights) = (table.get_column_widths(), table.get_row_heights());
    let (top, bottom) = (rows.0.min(rows.1), rows.0.max(rows.1).min(table.row_count.checked_sub(1)?));
    let (left, right) = (columns.0.min(columns.1), columns.0.max(columns.1).min(table.col_count.checked_sub(1)?));
    if top > bottom || left > right {
        return None;
    }
    let sum = |lengths: &[u32], first: u16, last: u16| lengths.get(usize::from(first)..=usize::from(last)).map(|part| part.iter().sum::<u32>());
    let mut kept = Vec::new();
    for mut cell in std::mem::take(&mut table.cells) {
        let (down, across) = (cell.row + cell.row_span.max(1) - 1, cell.col + cell.col_span.max(1) - 1);
        if cell.row > bottom || down < top || cell.col > right || across < left {
            continue;
        }
        // A merged cell that reaches past the block is kept as far as the block goes.
        let (row, down) = (cell.row.max(top), down.min(bottom));
        let (column, across) = (cell.col.max(left), across.min(right));
        if (row, down, column, across) != (cell.row, cell.row + cell.row_span.max(1) - 1, cell.col, cell.col + cell.col_span.max(1) - 1) {
            cell.width = sum(&widths, column, across).unwrap_or(cell.width);
            cell.height = sum(&heights, row, down).unwrap_or(cell.height);
        }
        (cell.row, cell.row_span) = (row - top, down - row + 1);
        (cell.col, cell.col_span) = (column - left, across - column + 1);
        kept.push(cell);
    }
    if kept.is_empty() {
        return None;
    }
    table.cells = kept;
    table.row_count = bottom - top + 1;
    table.col_count = right - left + 1;
    table.row_sizes = (0..table.row_count).map(|row| table.cells.iter().filter(|cell| cell.row == row).count() as i16).collect();
    table.zones.clear();
    table.caption = None;
    table.common.width = sum(&widths, left, right).unwrap_or(table.common.width);
    table.common.height = sum(&heights, top, bottom).unwrap_or(table.common.height);
    table.raw_ctrl_data.clear();
    table.raw_ctrl_seal = None;
    table.rebuild_grid();
    Some(())
}

// ---- a page for a phone ----

fn phone(model: &mut EngineModel, width: u32, height: u32, margin: u32) {
    let room = width.saturating_sub(margin * 2).max(2000);
    for section in &mut model.sections {
        let page = |page: &mut ::rhwp::model::page::PageDef| {
            page.width = width;
            page.height = height;
            page.landscape = false;
            page.attr &= !1;
            (page.margin_left, page.margin_right, page.margin_gutter) = (margin, margin, 0);
            (page.margin_top, page.margin_bottom) = (margin, margin);
            page.margin_header = page.margin_header.min(margin * 2);
            page.margin_footer = page.margin_footer.min(margin * 2);
        };
        page(&mut section.section_def.page_def);
        section.section_def.line_grid = 0;
        section.section_def.char_grid = 0;
        for control in section.paragraphs.iter_mut().flat_map(|paragraph| paragraph.controls.iter_mut()) {
            match control {
                Control::SectionDef(setup) => {
                    page(&mut setup.page_def);
                    setup.line_grid = 0;
                    setup.char_grid = 0;
                }
                Control::ColumnDef(columns) => *columns = ColumnDef { column_count: 1, same_width: true, ..ColumnDef::default() },
                _ => {}
            }
        }
        for paragraph in &mut section.paragraphs {
            // One column has no column to go on to.
            if matches!(paragraph.column_type, ColumnBreakType::Column | ColumnBreakType::MultiColumn) {
                (paragraph.column_type, paragraph.raw_break_type) = (ColumnBreakType::None, 0);
            }
            fit_paragraph(paragraph, room);
        }
    }
}

fn scaled(value: u32, room: u32, whole: u32) -> u32 {
    (u64::from(value) * u64::from(room) / u64::from(whole.max(1))) as u32
}

fn scaled_point(value: i32, room: u32, whole: u32) -> i32 {
    (i64::from(value) * i64::from(room) / i64::from(whole.max(1))) as i32
}

fn fit_paragraphs(paragraphs: &mut [Paragraph], room: u32) {
    for paragraph in paragraphs {
        fit_paragraph(paragraph, room);
    }
}

fn fit_paragraph(paragraph: &mut Paragraph, room: u32) {
    for control in &mut paragraph.controls {
        match control {
            Control::Table(table) => fit_table(table, room),
            Control::Picture(picture) => {
                let whole = picture.common.width;
                settle(&mut picture.common);
                if whole > room {
                    picture.common.width = room;
                    picture.common.height = scaled(picture.common.height, room, whole);
                    (picture.shape_attr.current_width, picture.shape_attr.current_height) = (picture.common.width, picture.common.height);
                    (picture.shape_attr.original_width, picture.shape_attr.original_height) = (picture.common.width, picture.common.height);
                    // Without corners of its own the picture fills its size.
                    (picture.border_x, picture.border_y) = ([0; 4], [0; 4]);
                    picture.shape_attr.raw_rendering.clear();
                    (picture.shape_attr.render_sx, picture.shape_attr.render_sy) = (1.0, 1.0);
                    (picture.shape_attr.render_tx, picture.shape_attr.render_ty) = (0.0, 0.0);
                }
                if let Some(caption) = &mut picture.caption {
                    caption.max_width = caption.max_width.min(room);
                    fit_paragraphs(&mut caption.paragraphs, room);
                }
            }
            Control::Shape(shape) => fit_shape(shape, room),
            Control::Header(header) => fit_paragraphs(&mut header.paragraphs, room),
            Control::Footer(footer) => fit_paragraphs(&mut footer.paragraphs, room),
            Control::Footnote(note) => fit_paragraphs(&mut note.paragraphs, room),
            Control::Endnote(note) => fit_paragraphs(&mut note.paragraphs, room),
            _ => {}
        }
    }
}

/// An object text runs beside stands above and below it on the narrow page, inside the column.
fn settle(common: &mut CommonObjAttr) {
    if common.treat_as_char {
        return;
    }
    if matches!(common.text_wrap, TextWrap::Square | TextWrap::Tight | TextWrap::Through) {
        common.text_wrap = TextWrap::TopAndBottom;
    }
    if !matches!(common.text_wrap, TextWrap::BehindText | TextWrap::InFrontOfText) {
        (common.horz_rel_to, common.horizontal_offset) = (HorzRelTo::Column, 0);
        if matches!(common.horz_align, HorzAlign::Inside | HorzAlign::Outside) {
            common.horz_align = HorzAlign::Left;
        }
    }
}

fn fit_table(table: &mut Table, room: u32) {
    settle(&mut table.common);
    let whole = table.get_column_widths().iter().sum::<u32>().max(table.common.width);
    let narrower = whole > room;
    if narrower {
        for cell in &mut table.cells {
            cell.width = scaled(cell.width, room, whole).max(200);
            cell.padding.left = cell.padding.left.min(283);
            cell.padding.right = cell.padding.right.min(283);
        }
        table.common.width = room;
        (table.outer_margin_left, table.outer_margin_right) = (0, 0);
        table.raw_ctrl_data.clear();
        table.raw_ctrl_seal = None;
    }
    for cell in &mut table.cells {
        let inside = cell.width.saturating_sub((cell.padding.left.max(0) as u32) + (cell.padding.right.max(0) as u32)).max(500);
        fit_paragraphs(&mut cell.paragraphs, inside);
    }
    if let Some(caption) = &mut table.caption {
        caption.max_width = caption.max_width.min(room);
        fit_paragraphs(&mut caption.paragraphs, room);
    }
}

fn fit_shape(shape: &mut ShapeObject, room: u32) {
    let whole = shape.common().width;
    settle(shape.common_mut());
    // A group's parts keep their places among themselves, so it stays as it is.
    if whole > room && !matches!(shape, ShapeObject::Group(_) | ShapeObject::Picture(_)) {
        let common = shape.common_mut();
        common.width = room;
        common.height = scaled(common.height, room, whole);
        let size = shape.shape_attr_mut();
        size.original_width = scaled(size.original_width, room, whole);
        size.original_height = scaled(size.original_height, room, whole);
        size.current_width = scaled(size.current_width, room, whole);
        size.current_height = scaled(size.current_height, room, whole);
        let point = |point: &mut ::rhwp::model::Point| {
            point.x = scaled_point(point.x, room, whole);
            point.y = scaled_point(point.y, room, whole);
        };
        match shape {
            ShapeObject::Line(line) => [&mut line.start, &mut line.end].into_iter().for_each(point),
            ShapeObject::Rectangle(rectangle) => {
                for value in rectangle.x_coords.iter_mut().chain(&mut rectangle.y_coords) {
                    *value = scaled_point(*value, room, whole);
                }
            }
            ShapeObject::Ellipse(ellipse) => [
                &mut ellipse.center, &mut ellipse.axis1, &mut ellipse.axis2, &mut ellipse.start1, &mut ellipse.end1, &mut ellipse.start2, &mut ellipse.end2,
            ].into_iter().for_each(point),
            ShapeObject::Arc(arc) => [&mut arc.center, &mut arc.axis1, &mut arc.axis2].into_iter().for_each(point),
            ShapeObject::Polygon(polygon) => polygon.points.iter_mut().for_each(point),
            ShapeObject::Curve(curve) => curve.points.iter_mut().for_each(point),
            _ => {}
        }
    }
    let inside = room.min(whole);
    if let Some(text) = shape.drawing_mut().and_then(|drawing| drawing.text_box.as_mut()) {
        text.max_width = text.max_width.min(inside);
        fit_paragraphs(&mut text.paragraphs, inside.saturating_sub(566).max(500));
    }
}

// ---- before the copy is written ----

/// Takes out what belongs to the source file: its raw records and the places of its lines, which
/// are worked out again when the copy is opened.
pub(super) fn prepare(model: &mut EngineModel) {
    model.doc_info.raw_stream = None;
    model.doc_info.raw_provenance = None;
    model.doc_properties.raw_data = None;
    model.doc_properties.section_count = model.sections.len() as u16;
    (model.doc_properties.caret_list_id, model.doc_properties.caret_para_id, model.doc_properties.caret_char_pos) = (0, 0, 0);
    for section in &mut model.sections {
        section.raw_stream = None;
        section.raw_provenance = None;
        clear_lines(&mut section.paragraphs);
    }
}

fn clear_lines(paragraphs: &mut [Paragraph]) {
    for paragraph in paragraphs {
        paragraph.line_segs.clear();
        paragraph.grid_folds.clear();
        paragraph.layout_space_metrics.clear();
        paragraph.layout_only_fill_lines = 0;
        paragraph.source_line_seg_vertical_pos = None;
        paragraph.invalidate_layout_inputs();
        for control in &mut paragraph.controls {
            match control {
                Control::Table(table) => {
                    for cell in &mut table.cells {
                        clear_lines(&mut cell.paragraphs);
                    }
                    if let Some(caption) = &mut table.caption {
                        clear_lines(&mut caption.paragraphs);
                    }
                }
                Control::Picture(picture) => {
                    if let Some(caption) = &mut picture.caption {
                        clear_lines(&mut caption.paragraphs);
                    }
                }
                Control::Shape(shape) => clear_shape_lines(shape),
                Control::Header(header) => clear_lines(&mut header.paragraphs),
                Control::Footer(footer) => clear_lines(&mut footer.paragraphs),
                Control::Footnote(note) => clear_lines(&mut note.paragraphs),
                Control::Endnote(note) => clear_lines(&mut note.paragraphs),
                _ => {}
            }
        }
    }
}

fn clear_shape_lines(shape: &mut ShapeObject) {
    if let ShapeObject::Group(group) = shape {
        for child in &mut group.children {
            clear_shape_lines(child);
        }
        return;
    }
    if let Some(text) = shape.drawing_mut().and_then(|drawing| drawing.text_box.as_mut()) {
        clear_lines(&mut text.paragraphs);
    }
}
