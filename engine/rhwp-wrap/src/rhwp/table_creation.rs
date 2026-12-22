use ::rhwp::document_core::{TableColumnWidths, TableCreationOptions};
use ::rhwp::model::{
    control::Control,
    document::{Document as EngineModel, Section},
    page::PageAreas,
    paragraph::{ColumnBreakType, Paragraph},
    raw_provenance::{record_digest, section_model_digest},
    shape::{CommonObjAttr, HorzAlign, HorzRelTo, TextFlow, TextWrap, VertAlign, VertRelTo},
    style::{BorderFill, BorderLineType},
};
use ::rhwp::renderer::render_tree::RenderNodeType;
use ::rhwp::DocumentCore;

use super::preservation::{
    ResourceState, copy_section_model, doc_info_can_rebuild, document_resource_state,
    document_resource_state_with_doc_info, other_section_state, raw_section_can_rebuild,
};
use super::table_rows::{complete_table_fragment, supports_simple_table};
use super::{EngineDocument, body_table, scalar_json_field, structurally_editable_paragraph};
use crate::{AppliedTableCreation, EditDocumentError, PageLength, TableAddress, TableCreationError, TableCreationLayout, TextPosition};

const MAX_AXIS: u16 = 256;
const MAX_CELLS: u32 = 4096;
/// The smallest row 표 만들기 accepts, 1 mm in HWPUNITs.
const MIN_ROW_HEIGHT: u32 = 283;
// Defaults used by the pinned native creation primitive, in HWPUNITs.
const OUTER_HORIZONTAL_MARGIN: u32 = 283 * 2;
const INNER_HORIZONTAL_PADDING: u32 = 510 * 2;

impl EngineDocument {
    pub(crate) fn insert_table_with_width(
        &mut self,
        at: TextPosition,
        rows: u16,
        columns: u16,
        width: PageLength,
    ) -> Result<AppliedTableCreation, TableCreationError> {
        match self.insert_table_in_plain_text(at, rows, columns, width) {
            Err(TableCreationError::Edit(EditDocumentError::UnsupportedContent)) => {
                self.between_halves(at, |document, own| document.insert_table_in_plain_text(own, rows, columns, width))
            }
            done => done,
        }
    }

    fn insert_table_in_plain_text(
        &mut self, at: TextPosition, rows: u16, columns: u16, width: PageLength,
    ) -> Result<AppliedTableCreation, TableCreationError> {
        use EditDocumentError::{EditFailed, InvalidRange, InvalidTableSize, RecoveryFailed, UnsupportedContent};
        use TableCreationError::{InvalidWidth, WouldChangeLayout};

        if !(1..=MAX_AXIS).contains(&rows) || !(1..=MAX_AXIS).contains(&columns)
            || u32::from(rows) * u32::from(columns) > MAX_CELLS
        {
            return Err(InvalidTableSize.into());
        }
        // Hangul 2024 (12-22) gives every column the width divided by their number, rounded down,
        // and the table their sum: 41954 makes 3 × 13984 = 41952, 5 × 8390 and 7 × 5993.
        let width = PageLength(width.0 - width.0 % u32::from(columns));
        let source = structurally_editable_paragraph(&self.core, at.paragraph)?;
        let scalar = source.text.get(..at.byte).ok_or(InvalidRange)?.chars().count();
        let section_index = at.paragraph.section;
        let document = self.core.document();
        let section = &document.sections[section_index];
        let settings = self.section_page_setup(section_index).map_err(|_| UnsupportedContent)?;
        if !super::page_setup::valid_geometry(settings) {
            return Err(UnsupportedContent.into());
        }
        // 여러 단 구역에서도 한글 2024 는 표 만들기 창의 너비·높이·글자처럼 취급을 받는다(12-17).
        // 표는 단 안에 놓이므로 너비는 문단이 든 단 정의의 단 너비 안이어야 한다.
        let columned = multi_column_section(section);
        let available = match self.column_widths_at(at.paragraph)? {
            Some(widths) => widths.iter().copied().max().unwrap_or(0),
            None => PageAreas::from_page_def(&section.section_def.page_def).body_area.width() as u32,
        };
        let lengths = distribute_width(width.0, columns, available).ok_or(InvalidWidth)?;
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(UnsupportedContent.into());
        }
        let placement = prepare_body(&mut expected, at, scalar)?;
        let border = BorderResource::prepare(document)?;
        let neighbors = other_section_state(document, section_index);
        let resources = document_resource_state(document);
        let mut would_change_layout = false;
        let options = TableCreationOptions {
            column_widths: Some(TableColumnWidths::Absolute(lengths.clone())),
            ..TableCreationOptions::default()
        };

        self.atomic_edit(|core| {
            let reply = core.create_table_with_options_native(
                section_index, at.paragraph.paragraph, scalar, rows, columns, &options,
            ).map_err(|_| EditFailed)?;
            let address = placement.address;
            // Hangul's placement first, then through the engine's table properties so the
            // section is laid out again with the placement and the split setting: a table taller
            // than a page is cut as it will be after any later edit or reopening (directly
            // changed fields keep the layout made without them).
            let attrs = match core.document_mut().sections.get_mut(section_index)
                .and_then(|section| section.paragraphs.get_mut(address.anchor.paragraph))
                .and_then(|paragraph| paragraph.controls.get_mut(address.control))
            {
                Some(Control::Table(made)) => {
                    place_like_hangul(made);
                    (made.attr, made.common.attr)
                }
                _ => return Err(EditFailed),
            };
            core.set_table_properties_native(section_index, address.anchor.paragraph, address.control,
                r#"{"pageBreak":2,"repeatHeader":true}"#).map_err(|_| EditFailed)?;
            match core.document_mut().sections.get_mut(section_index)
                .and_then(|section| section.paragraphs.get_mut(address.anchor.paragraph))
                .and_then(|paragraph| paragraph.controls.get_mut(address.control))
            {
                Some(Control::Table(made)) => {
                    split_at_page_edge_like_hangul(made);
                    (made.attr, made.common.attr) = attrs;
                }
                _ => return Err(EditFailed),
            }
            let document = core.document();
            let actual = document.sections.get(section_index).ok_or(EditFailed)?;
            let table = body_table(core, address).ok_or(EditFailed)?;
            if !reply_matches(&reply, address) || !new_table_matches(table, rows, &lengths, width, border.id)
                || !matches_section(expected, actual, &placement)
                || other_section_state(document, section_index) != neighbors
                || !border.preserves_other_resources(document, &resources)
            {
                return Err(EditFailed);
            }
            if !fits_body(core, address, rows, &lengths, width)? {
                if !fits_body_over_pages(core, address, rows, &lengths, width, columned)? {
                    would_change_layout = true;
                    return Err(EditFailed);
                }
                // Hangul saves a table over pages as tall as its rows on the first page, and in
                // columns as tall as its rows in the first column it stands in (12-17: 20 rows
                // after 30 lines in two 신문 or 평행 columns → 16666, 13 rows).
                super::text_to_table::fit_split_table_height(core, address)?;
            }
            Ok(AppliedTableCreation { table: address, rows, columns, width })
        }).map_err(|error| match error {
            RecoveryFailed => TableCreationError::Edit(RecoveryFailed),
            _ if would_change_layout => WouldChangeLayout,
            error => error.into(),
        })
    }

    /// The widths of the columns a body paragraph lies in, in HWPUNIT, under its section's last
    /// column definition at or before it; `None` in one column.
    fn column_widths_at(&self, at: crate::BodyParagraph) -> Result<Option<Vec<u32>>, EditDocumentError> {
        let section = self.core.document().sections.get(at.section).ok_or(EditDocumentError::ParagraphNotFound)?;
        match super::multi_column_break::governing_columns(section, at.paragraph) {
            Some(definition) if definition.column_count > 1 => self.column_widths_under(at.section, definition)
                .map(|widths| Some(widths.into_iter().map(|(width, _)| width.0).collect()))
                .map_err(|_| EditDocumentError::UnsupportedContent),
            _ => Ok(None),
        }
    }

    /// 표 만들기's 단에 맞춤 width at a body paragraph before the table's 1 mm outer margins: the
    /// narrowest column the paragraph's columns have, or the body width in one column.
    pub(crate) fn table_column_width_at(&self, at: crate::BodyParagraph) -> Result<PageLength, EditDocumentError> {
        let section = self.core.document().sections.get(at.section).ok_or(EditDocumentError::ParagraphNotFound)?;
        if at.paragraph >= section.paragraphs.len() {
            return Err(EditDocumentError::ParagraphNotFound);
        }
        let body = PageAreas::from_page_def(&section.section_def.page_def).body_area.width() as u32;
        let width = self.column_widths_at(at)?.and_then(|widths| widths.into_iter().min()).unwrap_or(body);
        Ok(PageLength(width))
    }

    /// Creates a table as [`Self::insert_table_with_width`] does, then applies 표 만들기's 높이 and
    /// 글자처럼 취급 in the same edit. Any failure leaves the document as it was.
    pub(crate) fn insert_table_with_layout(
        &mut self, at: TextPosition, rows: u16, columns: u16, width: PageLength, layout: TableCreationLayout,
    ) -> Result<AppliedTableCreation, TableCreationError> {
        if layout == TableCreationLayout::default() {
            return self.insert_table_with_width(at, rows, columns, width);
        }
        if layout.height.is_some_and(|height| height.0 / u32::from(rows.max(1)) < MIN_ROW_HEIGHT) {
            return Err(EditDocumentError::InvalidTableSize.into());
        }
        let snapshot = self.core.save_snapshot_native();
        let result = self.insert_table_with_width(at, rows, columns, width).and_then(|created| {
            // A table split over pages is made only as a body table that splits at the page
            // edge; 글자처럼 취급 and 표 위치 are proven for a table on one page.
            if (layout.treat_as_char || layout.position.is_some()) && table_pages(&self.core, created.table)? > 1 {
                return Err(TableCreationError::WouldChangeLayout);
            }
            self.apply_table_layout(created.table, rows, layout).map(|()| created).map_err(TableCreationError::from)
        });
        if result.is_err() && self.core.restore_snapshot_native(snapshot).is_err() {
            self.core.discard_snapshot_native(snapshot);
            return Err(EditDocumentError::RecoveryFailed.into());
        }
        self.core.discard_snapshot_native(snapshot);
        result
    }

    fn apply_table_layout(&mut self, table: TableAddress, rows: u16, layout: TableCreationLayout) -> Result<(), EditDocumentError> {
        use EditDocumentError::EditFailed;
        let (section, paragraph, control) = (table.anchor.section, table.anchor.paragraph, table.control);
        self.atomic_edit(|core| {
            if layout.treat_as_char {
                core.set_table_properties_native(section, paragraph, control, r#"{"treatAsChar":true}"#)
                    .map_err(|_| EditFailed)?;
            } else if let Some(position) = layout.position {
                core.set_table_properties_native(section, paragraph, control, &placement_json(position).ok_or(EditFailed)?)
                    .map_err(|_| EditFailed)?;
                // 본문 위치: the engine's table properties do not take it, so it goes on the model,
                // in the object attributes' bits 24-25 that the HWP writer keeps.
                if let Some(flow) = layout.text_flow {
                    let side = [TextFlow::BothSides, TextFlow::LeftOnly, TextFlow::RightOnly, TextFlow::LargestOnly]
                        .get(usize::from(flow)).copied().ok_or(EditFailed)?;
                    let Some(Control::Table(made)) = core.document_mut().sections.get_mut(section)
                        .and_then(|found| found.paragraphs.get_mut(paragraph)).and_then(|found| found.controls.get_mut(control))
                    else { return Err(EditFailed) };
                    made.common.text_flow = side;
                    made.attr = (made.attr & !(0x03 << 24)) | (u32::from(flow) << 24);
                    // The HWP writer reuses the control's stored bytes, whose first four are these flags.
                    if let Some(flags) = made.raw_ctrl_data.get_mut(0..4) {
                        let value = u32::from_le_bytes([flags[0], flags[1], flags[2], flags[3]]);
                        flags.copy_from_slice(&((value & !(0x03 << 24)) | (u32::from(flow) << 24)).to_le_bytes());
                    }
                }
            }
            let row_heights = layout.height.map(|height| chosen_row_heights(height.0, rows));
            let wanted_height = |heights: &[u32], cell: &::rhwp::model::table::Cell| -> u32 {
                heights.iter().skip(usize::from(cell.row)).take(usize::from(cell.row_span.max(1))).sum()
            };
            if let Some(heights) = row_heights.as_deref() {
                let current = body_table(core, table).ok_or(EditFailed)?;
                let updates: Vec<String> = current.cells.iter().enumerate().map(|(index, cell)| {
                    let wanted = i64::from(wanted_height(heights, cell));
                    format!(r#"{{"cellIdx":{index},"heightDelta":{}}}"#, wanted - i64::from(cell.height))
                }).collect();
                core.resize_table_cells_by_cell_path_native(section, paragraph, &[(control, 0, 0)], &format!("[{}]", updates.join(",")))
                    .map_err(|_| EditFailed)?;
                // The table is as tall as its chosen rows (Hangul 2024, 12-19: 40.0 mm → 11338): the
                // engine's resize keeps the 1000-unit lines a new table's 282-unit cells are drawn
                // with on top of them (16338).
                let total: u32 = heights.iter().sum();
                match core.document_mut().sections.get_mut(section).and_then(|found| found.paragraphs.get_mut(paragraph))
                    .and_then(|found| found.controls.get_mut(control))
                {
                    Some(Control::Table(made)) => {
                        made.common.height = total;
                        if let Some(bytes) = made.raw_ctrl_data.get_mut(16..20) {
                            bytes.copy_from_slice(&total.to_le_bytes());
                        }
                    }
                    _ => return Err(EditFailed),
                }
                core.remeasure_resized_table_native(section, paragraph, control).map_err(|_| EditFailed)?;
                // Hangul stores the first part's height with chosen row heights too (12-18: 20
                // rows of 2282 after 30 lines in two 신문 or 평행 columns → 15974, 7 rows; 30 rows
                // after 5 lines → 57050, 25 rows).
                if !layout.treat_as_char {
                    super::text_to_table::fit_split_table_height(core, table)?;
                }
            }
            let result = body_table(core, table).ok_or(EditFailed)?;
            let heights_match = row_heights.as_deref().is_none_or(|heights| result.cells.iter().all(|cell| {
                cell.height == wanted_height(heights, cell)
            }));
            if (layout.treat_as_char && !result.common.treat_as_char) || !heights_match {
                return Err(EditFailed);
            }
            if !layout.treat_as_char && layout.position.is_some_and(|position| !placed_as(&result.common, position)) {
                return Err(EditFailed);
            }
            Ok(())
        })
    }
}

/// The rows 표 만들기's 높이 (임의 값, the whole table) gives `rows` rows: Hangul 2024 (12-19, its
/// dialog through a private instance) stores each cell the height over the rows, the rows left
/// over one unit taller from the bottom (40.0 mm = 11338 over 5 rows → 2267, 2267, 2268, 2268,
/// 2268; 14173 over 7 → 2024 ×2, 2025 ×5), so the table is as tall as typed.
pub(crate) fn chosen_row_heights(height: u32, rows: u16) -> Vec<u32> {
    let rows = u32::from(rows.max(1));
    let (base, left) = (height / rows, height % rows);
    (0..rows).map(|row| base + u32::from(row >= rows - left)).collect()
}

/// The engine's table properties for 표 위치 (see [`crate::TableCreationLayout::position`]).
fn placement_json([wrap, across, down]: [u8; 3]) -> Option<String> {
    let wrap = ["Square", "TopAndBottom", "InFrontOfText", "BehindText"].get(usize::from(wrap))?;
    let across = ["Left", "Center", "Right"].get(usize::from(across))?;
    let (relative, down) = [("Para", "Top"), ("Page", "Center"), ("Page", "Bottom")].get(usize::from(down))?;
    Some(format!(
        r#"{{"treatAsChar":false,"textWrap":"{wrap}","horzRelTo":"Column","horzAlign":"{across}","vertRelTo":"{relative}","vertAlign":"{down}"}}"#
    ))
}

/// Whether a table's placement is 표 위치's `position`.
fn placed_as(common: &CommonObjAttr, [wrap, across, down]: [u8; 3]) -> bool {
    let wrap_matches = matches!(
        (wrap, common.text_wrap),
        (0, TextWrap::Square) | (1, TextWrap::TopAndBottom) | (2, TextWrap::InFrontOfText) | (3, TextWrap::BehindText)
    );
    let across_matches = common.horz_rel_to == HorzRelTo::Column && matches!(
        (across, common.horz_align),
        (0, HorzAlign::Left) | (1, HorzAlign::Center) | (2, HorzAlign::Right)
    );
    let down_matches = matches!(
        (down, common.vert_rel_to, common.vert_align),
        (0, VertRelTo::Para, VertAlign::Top) | (1, VertRelTo::Page, VertAlign::Center) | (2, VertRelTo::Page, VertAlign::Bottom)
    );
    wrap_matches && across_matches && down_matches && !common.treat_as_char
}

/// Whether any of a section's column definitions has two or more columns.
fn multi_column_section(section: &Section) -> bool {
    section.paragraphs.iter().flat_map(|paragraph| &paragraph.controls)
        .any(|control| matches!(control, Control::ColumnDef(columns) if columns.column_count > 1))
}

fn distribute_width(width: u32, columns: u16, available: u32) -> Option<Vec<u32>> {
    let count = u32::from(columns);
    let base = width / count;
    if base <= INNER_HORIZONTAL_PADDING || width > available.saturating_sub(OUTER_HORIZONTAL_MARGIN) {
        return None;
    }
    let remainder = width % count;
    Some((0..count).map(|column| base + u32::from(column < remainder)).collect())
}

struct BodyPlacement {
    address: TableAddress,
    replaces_empty: bool,
}

fn prepare_body(expected: &mut Section, at: TextPosition, scalar: usize) -> Result<BodyPlacement, EditDocumentError> {
    let index = at.paragraph.paragraph;
    let source = &mut expected.paragraphs[index];
    let table_index;
    let control;
    let replaces_empty = source.text.is_empty();
    if replaces_empty {
        if source.style_id != 0 || source.numbering_restart.is_some()
            || source.raw_header_extra.get(10..).is_some_and(|tail| tail.iter().any(|&byte| byte != 0))
            || (!source.controls.is_empty() && (source.raw_break_type & !0x03 != 0
                || matches!(source.column_type, ColumnBreakType::Page | ColumnBreakType::Column)
                || source.page_break_synthesized))
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        table_index = index;
        control = source.controls.len();
        source.align_ctrl_data_records();
    } else {
        // The paragraph is cut at the caret and the table goes between the halves, as in
        // Hangul 2024 (12-22): the start leaves an empty paragraph above, the end one below.
        table_index = index + 1;
        control = 0;
        {
            let offsets = source.char_offsets.iter().copied();
            if source.char_offsets.len() != source.text.chars().count()
                || !source.char_offsets.is_sorted()
                || !offsets.zip(source.text.chars()).all(|(offset, ch)| offset.checked_add(ch.len_utf16() as u32).is_some())
            {
                return Err(EditDocumentError::UnsupportedContent);
            }
            let original = source.text.clone();
            let tail = source.split_at(scalar);
            if source.text != original[..at.byte] || tail.text != original[at.byte..] {
                return Err(EditDocumentError::UnsupportedContent);
            }
            expected.paragraphs.insert(index + 1, tail);
        }
    }
    Ok(BodyPlacement {
        address: TableAddress { anchor: crate::BodyParagraph { paragraph: table_index, ..at.paragraph }, control },
        replaces_empty,
    })
}

fn reply_matches(reply: &str, address: TableAddress) -> bool {
    let Some(fields) = reply.trim().strip_prefix("{\"ok\":true,").and_then(|reply| reply.strip_suffix('}')) else {
        return false;
    };
    let mut fields = fields.split(',');
    fields.next().and_then(|field| scalar_json_field(field, "\"paraIdx\"")) == Some(address.anchor.paragraph)
        && fields.next().and_then(|field| scalar_json_field(field, "\"controlIdx\"")) == Some(address.control)
        && fields.next().is_none()
}

fn matches_section(mut expected: Section, actual: &Section, placement: &BodyPlacement) -> bool {
    let mut previous = copy_section_model(actual);
    let table_index = placement.address.anchor.paragraph;
    // A table in an empty paragraph gets an empty paragraph below; one between the halves of a
    // cut paragraph adds only its own paragraph.
    if previous.paragraphs.len() != expected.paragraphs.len() + 1
        || (placement.replaces_empty && previous.paragraphs.get(table_index + 1).is_none_or(|neighbor| !plain_empty(neighbor)))
    {
        return false;
    }
    if placement.replaces_empty {
        previous.paragraphs.remove(table_index + 1);
    }
    if placement.replaces_empty {
        let original = &expected.paragraphs[table_index];
        let host = &mut previous.paragraphs[table_index];
        if !host.text.is_empty() || host.para_shape_id != original.para_shape_id
            || host.style_id != original.style_id || original.controls.len() + 1 != host.controls.len()
            || host.ctrl_data_records.len() != host.controls.len()
            || record_digest(&original.controls.as_slice()) != record_digest(&&host.controls[..placement.address.control])
            || original.ctrl_data_records != host.ctrl_data_records[..placement.address.control]
            || (original.controls.is_empty() && (original.column_type != host.column_type
                || original.raw_break_type != host.raw_break_type
                || original.page_break_synthesized != host.page_break_synthesized))
        {
            return false;
        }
        *host = original.clone();
    } else {
        let host = previous.paragraphs.remove(table_index);
        if !host.text.is_empty() || host.controls.len() != 1 {
            return false;
        }
    }
    for (before, after) in expected.paragraphs.iter_mut().zip(&previous.paragraphs) {
        // The new table introduces normal paragraph flow and can regenerate cached rows.
        before.line_segs.clone_from(&after.line_segs);
        before.layout_only_fill_lines = after.layout_only_fill_lines;
        before.hwpx_axis_shift = after.hwpx_axis_shift;
    }
    section_model_digest(&expected) == section_model_digest(&previous)
}

fn plain_empty(paragraph: &Paragraph) -> bool {
    paragraph.text.is_empty() && paragraph.controls.is_empty()
        && paragraph.column_type == ColumnBreakType::None && paragraph.numbering_restart.is_none()
        && !super::has_unmapped_annotations(paragraph)
}

/// Hangul 2024's Ctrl+N,T table splits at a page edge (HWPX pageBreak="CELL", the engine's row
/// break; HWP table attribute bits 0-1 = 2) with 제목 줄 자동 반복 on (bit 2) and no title cell,
/// so the repeat repeats nothing (12-13, as cell tables already are made). The engine lays such a
/// table out over pages as Hangul does (patch `-ug`).
pub(super) fn split_at_page_edge_like_hangul(table: &mut ::rhwp::model::table::Table) {
    table.page_break = ::rhwp::model::table::TablePageBreak::RowBreak;
    table.repeat_header = true;
    table.raw_table_record_attr = (table.raw_table_record_attr & !0x07) | 0x06;
}

/// Hangul 2024 places its Ctrl+N,T body table from the column (`horzRelTo="COLUMN"`, left, no
/// offset), kept in the body (`flowWithText="1"`) and numbered as a table
/// (`numberingType="TABLE"`): the table sits at the column's left edge whatever the caret
/// paragraph's margins or indent are (measured 12-13: plain, left margin, indent, right margin
/// and hanging paragraphs all give HWP object attributes 0x082A2210 and the same drawn place).
/// The engine's creation primitive places it from the paragraph, shifted by its left margin.
/// HWP keeps these in the object attribute bits (8-9 horizontal relation 2, 13 flow with text,
/// 26-28 numbering kind 2), stored twice in the engine's control record; both copies change.
pub(super) fn place_like_hangul(table: &mut ::rhwp::model::table::Table) {
    use ::rhwp::model::shape::ObjectNumberingType;
    table.common.flow_with_text = true;
    table.common.horz_rel_to = HorzRelTo::Column;
    table.common.horz_align = HorzAlign::Left;
    table.common.horizontal_offset = 0;
    table.common.numbering_type = ObjectNumberingType::Table;
    table.common.hwp5_gen_shape_attr_bit26 = false;
    table.common.hwp5_gen_shape_attr_bit28 = false;
    let hangul = |flags: u32| {
        (flags & !((0x03 << 8) | (0x07 << 10) | (1 << 13) | (0x07 << 26))) | (2 << 8) | (1 << 13) | (2 << 26)
    };
    table.common.attr = hangul(table.common.attr);
    table.attr = hangul(table.attr);
    if let Some(stored) = table.raw_ctrl_data.get_mut(0..4) {
        let flags = u32::from_le_bytes([stored[0], stored[1], stored[2], stored[3]]);
        stored.copy_from_slice(&hangul(flags).to_le_bytes());
    }
    if let Some(offset) = table.raw_ctrl_data.get_mut(8..12) {
        offset.copy_from_slice(&0u32.to_le_bytes());
    }
    if table.raw_ctrl_seal.is_some() {
        table.raw_ctrl_seal = Some(record_digest(&table.common));
    }
}

fn new_table_matches(
    table: &::rhwp::model::table::Table, rows: u16, lengths: &[u32], width: PageLength, border_id: u16,
) -> bool {
    table.row_count == rows && usize::from(table.col_count) == lengths.len()
        && table.common.width == width.0 && table.get_column_widths() == lengths
        && table.raw_ctrl_data.get(12..16) == Some(&width.0.to_le_bytes())
        && table.border_fill_id == border_id && supports_simple_table(table)
        && table.cells.iter().all(|cell| {
            cell.border_fill_id == border_id && cell.paragraphs.len() == 1 && plain_empty(&cell.paragraphs[0])
        })
}

struct BorderResource {
    id: u16,
    appended: bool,
}

impl BorderResource {
    fn prepare(document: &EngineModel) -> Result<Self, EditDocumentError> {
        let borders = &document.doc_info.border_fills;
        let existing = borders.iter().position(solid_border);
        if existing.is_none() && !doc_info_can_rebuild(document) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let id = u16::try_from(existing.unwrap_or(borders.len()) + 1)
            .map_err(|_| EditDocumentError::UnsupportedContent)?;
        Ok(Self { id, appended: existing.is_none() })
    }

    fn preserves_other_resources(&self, document: &EngineModel, expected: &ResourceState) -> bool {
        if !self.appended {
            return &document_resource_state(document) == expected;
        }
        let mut doc_info = document.doc_info.clone();
        if doc_info.border_fills.len() != usize::from(self.id) || !doc_info.border_fills.pop().as_ref().is_some_and(solid_border) {
            return false;
        }
        &document_resource_state_with_doc_info(document, &doc_info) == expected
    }
}

fn solid_border(border: &BorderFill) -> bool {
    border.borders.iter().all(|edge| edge.line_type == BorderLineType::Solid && edge.width >= 1)
}

fn fits_body(
    core: &DocumentCore, address: TableAddress, rows: u16, lengths: &[u32], width: PageLength,
) -> Result<bool, EditDocumentError> {
    // One HWPUNIT at the native renderer's 96 DPI is 1/75 DIP.
    let close = |rendered: f64, expected: u32| (rendered - f64::from(expected) / 75.0).abs() <= 0.02;
    let mut found = false;
    for page in 0..core.page_count() {
        let tree = core.build_page_render_tree(page).map_err(|_| EditDocumentError::EditFailed)?;
        match complete_table_fragment(&tree.root, address, rows, lengths.len() as u16) {
            Ok(None) => (),
            Ok(Some(node)) if !found && close(node.bbox.width, width.0) => {
                found = true;
                if !node.children.iter().all(|child| match &child.node_type {
                    RenderNodeType::TableCell(cell) => close(child.bbox.width, lengths[usize::from(cell.col)]),
                    _ => true,
                }) {
                    return Ok(false);
                }
            }
            _ => return Ok(false),
        }
    }
    Ok(found)
}

/// The number of pages a body table is drawn on.
fn table_pages(core: &DocumentCore, address: TableAddress) -> Result<u32, EditDocumentError> {
    fn drawn(node: &::rhwp::renderer::render_tree::RenderNode, address: TableAddress) -> bool {
        if let RenderNodeType::Table(table) = &node.node_type {
            if table.section_index == Some(address.anchor.section) && table.para_index == Some(address.anchor.paragraph)
                && table.control_index == Some(address.control) && table.cell_context.is_none()
            {
                return true;
            }
        }
        node.children.iter().any(|child| drawn(child, address))
    }
    let mut pages = 0;
    for page in 0..core.page_count() {
        let tree = core.build_page_render_tree(page).map_err(|_| EditDocumentError::EditFailed)?;
        pages += u32::from(drawn(&tree.root, address));
    }
    Ok(pages)
}

/// A new table taller than the body: Hangul 2024's 표 만들기 makes it and splits it over pages
/// (12-13, a 90-row table after five lines filled two pages as soon as it was made). The new
/// table splits at the page edge like Hangul's (patch `-ug`), so it is made when every page's
/// part lies inside the body, with the table's and each cell's width as requested, and every
/// cell is drawn on some page. In a section with columns (`columned`) the table may go on in the
/// next column, so a page may hold several parts.
fn fits_body_over_pages(
    core: &DocumentCore, address: TableAddress, rows: u16, lengths: &[u32], width: PageLength, columned: bool,
) -> Result<bool, EditDocumentError> {
    use super::{intersect_rects, page_rect};
    use ::rhwp::renderer::render_tree::RenderNode;
    fn parts<'a>(node: &'a RenderNode, address: TableAddress, clip: crate::Rect, found: &mut Vec<(&'a RenderNode, crate::Rect)>) {
        if !node.visible || node.editor_only {
            return;
        }
        let mut clip = clip;
        match &node.node_type {
            RenderNodeType::Table(table) => {
                if table.section_index == Some(address.anchor.section) && table.para_index == Some(address.anchor.paragraph)
                    && table.control_index == Some(address.control) && table.cell_context.is_none()
                {
                    found.push((node, clip));
                }
                return;
            }
            RenderNodeType::Body { clip_rect } => {
                let Some(bounds) = intersect_rects(clip, page_rect(node.bbox))
                    .and_then(|body| clip_rect.map_or(Some(body), |inner| intersect_rects(body, page_rect(inner))))
                else { return };
                clip = bounds;
            }
            RenderNodeType::Header | RenderNodeType::Footer | RenderNodeType::MasterPage
            | RenderNodeType::FootnoteArea | RenderNodeType::TextBox | RenderNodeType::Group(_) => return,
            _ => {}
        }
        for child in &node.children {
            parts(child, address, clip, found);
        }
    }
    // One HWPUNIT at the native renderer's 96 DPI is 1/75 DIP.
    let close = |rendered: f64, expected: u32| (rendered - f64::from(expected) / 75.0).abs() <= 0.02;
    let inside = |inner: crate::Rect, bounds: crate::Rect| {
        inner.width > 0.0 && inner.height > 0.0 && inner.x >= bounds.x - 0.02 && inner.y >= bounds.y - 0.02
            && inner.x + inner.width <= bounds.x + bounds.width + 0.02
            && inner.y + inner.height <= bounds.y + bounds.height + 0.02
    };
    let columns = lengths.len();
    let mut drawn = vec![false; usize::from(rows) * columns];
    let mut pages = 0;
    for page in 0..core.page_count() {
        let tree = core.build_page_render_tree(page).map_err(|_| EditDocumentError::EditFailed)?;
        let mut found = Vec::new();
        parts(&tree.root, address, page_rect(tree.root.bbox), &mut found);
        if found.len() > 1 && !columned {
            return Ok(false);
        }
        for &(node, clip) in &found {
            pages += 1;
            if !close(node.bbox.width, width.0) || !inside(page_rect(node.bbox), clip) {
                return Ok(false);
            }
            for child in &node.children {
                let RenderNodeType::TableCell(cell) = &child.node_type else { continue };
                let slot = usize::from(cell.row) * columns + usize::from(cell.col);
                if !child.visible || child.editor_only || (cell.row_span, cell.col_span) != (1, 1)
                    || usize::from(cell.col) >= columns || slot >= drawn.len()
                    || !close(child.bbox.width, lengths[usize::from(cell.col)]) || !inside(page_rect(child.bbox), clip)
                {
                    return Ok(false);
                }
                drawn[slot] = true;
            }
        }
    }
    // `pages` counts the parts drawn.
    Ok(pages > 1 && drawn.iter().all(|&cell| cell))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        BodyParagraph, CellParagraph, Document, DocumentEdit, DocumentFormat, FontWeight,
        NewDocument, PageOrientation, PageRange, TableColumnSide, new_document, open_document,
    };

    const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };
    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];
    const CUSTOM: PageLength = PageLength(21_501);

    fn encodings(document: &Document) -> [Vec<u8>; 2] {
        FORMATS.map(|format| document.encode(format).unwrap())
    }

    fn assert_widths(document: &Document, address: TableAddress, widths: &[u32], page: u32) {
        let table = body_table(&document.inner.core, address).unwrap();
        assert_eq!(table.get_column_widths(), widths);
        assert_eq!(table.common.width, widths.iter().sum::<u32>());
        let layout = document.layout(PageRange(page..page + 1)).unwrap();
        for cell in layout.pages[0].table_cells.iter().filter(|cell| cell.table == address) {
            let width = f64::from(widths[usize::from(cell.column)]) / 75.0;
            assert!((cell.bounds.width - width).abs() < 0.02);
        }
        assert_eq!(layout.pages[0].table_cells.iter().filter(|cell| cell.table == address).count(), usize::from(table.row_count) * widths.len());
    }

    /// Hangul 2024 (표 만들기 through COM, 12-13) stores a new cell's line as wide as the cell less
    /// its inner margins (510 each side), rounded down to 4: 20977-wide cells of a 2-column table
    /// get 19956, 13984-wide cells of a 3-column table 12964. Jueony's new tables store the same,
    /// live and in HWP and HWPX.
    #[test]
    fn new_table_cells_take_hanguls_line_width() {
        for (columns, width, cell_width, line) in [(2u16, 41_954, 20_977, 19_956), (3, 41_952, 13_984, 12_964)] {
            let mut document = new_document(NewDocument::default()).unwrap();
            let at = TextPosition { paragraph: FIRST, byte: 0 };
            let table = document.insert_table_with_width(at, 2, columns, PageLength(width)).unwrap().table;
            let lines = |document: &Document| -> Vec<(u32, i32)> {
                let table = body_table(&document.inner.core, table).unwrap();
                table.cells.iter().flat_map(|cell| cell.paragraphs.iter()
                    .flat_map(|paragraph| paragraph.line_segs.iter().map(|line| (cell.width, line.segment_width)))).collect()
            };
            let expected = vec![(cell_width, line); 2 * usize::from(columns)];
            assert_eq!(lines(&document), expected, "{columns} columns");
            for (format, bytes) in FORMATS.into_iter().zip(encodings(&document)) {
                assert_eq!(lines(&open_document(&bytes).unwrap()), expected, "{columns} columns {format:?}");
            }
            let hwpx = document.encode(DocumentFormat::Hwpx).unwrap();
            let section = ::rhwp::parser::hwpx::reader::HwpxReader::open(&hwpx).unwrap().read_file("Contents/section0.xml").unwrap();
            assert_eq!(section.matches(&format!(r#"horzsize="{line}""#)).count(), 2 * usize::from(columns), "{section}");
        }
    }

    /// Measurement aid (12-16, multi-column unsplit tables): prints, for each file named in
    /// JUEONY_XC_PROBE (separated by `;`), each page's tables and the first and last body line of
    /// each text column (grouped by x), live and reopened as HWP and HWPX.
    #[test]
    #[ignore]
    fn probe_multicolumn_unsplit_pages() {
        let Ok(files) = std::env::var("JUEONY_XC_PROBE") else { return };
        let report = |label: &str, document: &Document| {
            let layout = document.layout(PageRange(0..document.inner.core.page_count())).unwrap();
            for page in &layout.pages {
                let mut columns: Vec<(f64, Vec<(String, f64)>)> = Vec::new();
                for (text, x, y) in words(page) {
                    match columns.iter_mut().find(|column| (column.0 - x).abs() < 40.0) {
                        Some(column) => column.1.push((text, y)),
                        None => columns.push((x, vec![(text, y)])),
                    }
                }
                let rows: Vec<&str> = page.text.iter().map(|run| run.text.trim())
                    .filter(|text| text.starts_with('r') && text[1..].starts_with(|c: char| c.is_ascii_digit())).collect();
                println!("{label} page {}: tables {:?} rows {:?}..{:?}", page.index, page.tables, rows.first(), rows.last());
                for (x, lines) in &columns {
                    println!("    x {x:.1}: {} lines {:?} .. {:?}", lines.len(), lines.first(), lines.last());
                }
            }
        };
        for file in files.split(';').filter(|file| !file.is_empty()) {
            let document = open_document(&std::fs::read(file).unwrap()).unwrap();
            report(file, &document);
            for (format, reopened) in reopened(&document) {
                report(&format!("{file} {format:?}"), &reopened);
            }
        }
    }

    /// Measurement aid for the body-table page split comparison with Hangul 2024 (12-13): prints,
    /// for each file named in JUEONY_UE_PROBE (separated by `;`), the rows of its body tables on
    /// each page as laid out, as saved and with the page split settings cleared (`NONE`). With
    /// JUEONY_UE_OWN set it first builds Jueony's own copies of the two documents Hangul made
    /// (5 lines, a labelled 90×3 table with three 4-line rows, or a 60×3 table with a 10-line row
    /// 38) and prints them unsplit and as `CELL` with 제목 줄 반복, live and reopened.
    #[test]
    #[ignore]
    fn probe_long_table_pages() {
        use ::rhwp::model::table::TablePageBreak;
        let Ok(files) = std::env::var("JUEONY_UE_PROBE") else { return };
        let report = |label: &str, document: &Document| {
            let layout = document.layout(PageRange(0..document.inner.core.page_count())).unwrap();
            for page in &layout.pages {
                let mut rows: Vec<u16> = page.table_cells.iter().filter(|cell| cell.column == 0).map(|cell| cell.row).collect();
                rows.dedup();
                let first = page.table_cells.iter().find(|cell| cell.column == 0);
                let last = page.table_cells.iter().filter(|cell| cell.column == 0).last();
                let text: Vec<&str> = page.text.iter().map(|run| run.text.as_str()).filter(|text| text.starts_with('r') || text.starts_with("end") || text.starts_with("bef")).collect();
                println!(
                    "{label} page {}: rows {:?}..{:?} top {:?} bottom {:?} tables {:?} text {} .. {}",
                    page.index, rows.first(), rows.last(), first.map(|cell| cell.bounds.y),
                    last.map(|cell| cell.bounds.y + cell.bounds.height), page.tables,
                    text.first().unwrap_or(&""), text.last().unwrap_or(&""),
                );
            }
        };
        // Jueony's own copies of Hangul's documents: 5 lines, a 3-column table with each row
        // labelled, some rows of several lines, and "end".
        let own = if std::env::var("JUEONY_UE_OWN").is_ok() {
            vec![("own full90", 90usize, vec![20usize, 47, 52], 4usize), ("own straddle", 60, vec![38], 10)]
        } else {
            Vec::new()
        };
        for (name, rows, tall, lines) in own {
            let mut document = new_document(NewDocument::default()).unwrap();
            let core = &mut document.inner.core;
            for line in 1..=5 {
                core.insert_text_native(0, line - 1, 0, &format!("before {line}")).unwrap();
                core.split_paragraph_native(0, line - 1, 8, None).unwrap();
            }
            core.create_table_native(0, 5, 0, rows as u16, 3).unwrap();
            for row in 0..rows {
                let cell = row * 3;
                core.insert_text_in_cell_native(0, 5, 0, cell, 0, 0, &format!("r{}", row + 1)).unwrap();
                if tall.contains(&(row + 1)) {
                    for line in 2..=lines {
                        let at = format!("r{}", row + 1).len();
                        let previous = line - 2;
                        let offset = if line == 2 { at } else { format!("r{} line {}", row + 1, line - 1).len() };
                        core.split_paragraph_in_cell_native(0, 5, 0, cell, previous, offset, None).unwrap();
                        core.insert_text_in_cell_native(0, 5, 0, cell, previous + 1, 0, &format!("r{} line {line}", row + 1)).unwrap();
                    }
                }
            }
            let last = core.document().sections[0].paragraphs.len() - 1;
            core.insert_text_native(0, last, 0, "end").unwrap();
            report(&format!("{name} NONE"), &document);
            let saved = document.encode(crate::DocumentFormat::Hwpx).unwrap();
            report(&format!("{name} NONE reopened"), &open_document(&saved).unwrap());
            let mut staged = document.inner.core.document().clone();
            if let Control::Table(table) = &mut staged.sections[0].paragraphs[5].controls[0] {
                table.page_break = TablePageBreak::RowBreak;
                table.repeat_header = true;
                table.raw_table_record_attr = (table.raw_table_record_attr & !0x07) | 0x06;
            }
            staged.sections[0].raw_stream = None;
            document.inner.core.set_document(staged);
            report(&format!("{name} CELL"), &document);
            let saved = document.encode(crate::DocumentFormat::Hwpx).unwrap();
            if let Ok(folder) = std::env::var("JUEONY_UE_OUT") {
                std::fs::write(std::path::Path::new(&folder).join(format!("{}.hwpx", name.replace(' ', "-"))), &saved).unwrap();
            }
            report(&format!("{name} CELL reopened"), &open_document(&saved).unwrap());
        }
        for file in files.split(';').filter(|file| !file.is_empty()) {
            let bytes = std::fs::read(file).unwrap();
            let document = open_document(&bytes).unwrap();
            report(&format!("{file} as saved"), &document);
            let mut plain = open_document(&bytes).unwrap();
            let mut staged = plain.inner.core.document().clone();
            for paragraph in &mut staged.sections[0].paragraphs {
                for control in &mut paragraph.controls {
                    if let Control::Table(table) = control {
                        table.page_break = TablePageBreak::None;
                        table.repeat_header = false;
                        table.raw_table_record_attr &= !0x07;
                    }
                }
            }
            staged.sections[0].raw_stream = None;
            plain.inner.core.set_document(staged);
            report(&format!("{file} NONE"), &plain);
        }
    }

    /// Five lines, then a body table made by the engine primitive Ctrl+N,T uses, with Hangul
    /// 2024's widths (3 columns of 13984) and Ctrl+N,T's page split settings, each row labelled
    /// `rN` in its first cell; the rows in `tall` hold `lines` paragraphs (`rN`, `rN line 2`,
    /// ...). "end" follows the table.
    /// Hangul 2024 made the same documents through COM for the 12-13 comparison (`long-table-*`
    /// fixtures).
    fn long_table(rows: u16, tall: &[u16], lines: usize) -> Document {
        let mut document = new_document(NewDocument::default()).unwrap();
        let core = &mut document.inner.core;
        for line in 1..=5 {
            core.insert_text_native(0, line - 1, 0, &format!("before {line}")).unwrap();
            core.split_paragraph_native(0, line - 1, 8, None).unwrap();
        }
        let options = TableCreationOptions {
            column_widths: Some(TableColumnWidths::Absolute(vec![13_984; 3])),
            ..TableCreationOptions::default()
        };
        core.create_table_with_options_native(0, 5, 0, rows, 3, &options).unwrap();
        let (paragraph, control) = (5, 0);
        let mut staged = core.document().clone();
        let Control::Table(table) = &mut staged.sections[0].paragraphs[paragraph].controls[control] else { panic!("no table") };
        split_at_page_edge_like_hangul(table);
        place_like_hangul(table);
        staged.sections[0].raw_stream = None;
        core.set_document(staged);
        for row in 1..=rows {
            let cell = usize::from(row - 1) * 3;
            core.insert_text_in_cell_native(0, paragraph, control, cell, 0, 0, &format!("r{row}")).unwrap();
            if tall.contains(&row) {
                for line in 2..=lines {
                    let previous = if line == 2 { format!("r{row}") } else { format!("r{row} line {}", line - 1) };
                    core.split_paragraph_in_cell_native(0, paragraph, control, cell, line - 2, previous.len(), None).unwrap();
                    core.insert_text_in_cell_native(0, paragraph, control, cell, line - 1, 0, &format!("r{row} line {line}")).unwrap();
                }
            }
        }
        let last = core.document().sections[0].paragraphs.len() - 1;
        core.insert_text_native(0, last, 0, "end").unwrap();
        document
    }

    /// The document with its body tables set to 나누지 않음 without 제목 줄 반복.
    fn unsplit(document: &Document) -> Document {
        use ::rhwp::model::table::TablePageBreak;
        let mut copy = open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        let mut staged = copy.inner.core.document().clone();
        for control in staged.sections[0].paragraphs.iter_mut().flat_map(|paragraph| &mut paragraph.controls) {
            if let Control::Table(table) = control {
                table.page_break = TablePageBreak::None;
                table.repeat_header = false;
                table.raw_table_record_attr &= !0x07;
            }
        }
        staged.sections[0].raw_stream = None;
        copy.inner.core.set_document(staged);
        copy
    }

    /// `unsplit` on paper three times as tall, so a long table fits on the first page and stands
    /// where an unsplit table stands; on the real paper Hangul 2024 moves an unsplit table taller
    /// than the body to the next page (12-14, `unsplit_table_taller_than_the_body_*`).
    fn unsplit_on_tall_paper(document: &Document) -> Document {
        let mut copy = unsplit(document);
        let mut staged = copy.inner.core.document().clone();
        let page = &mut staged.sections[0].section_def.page_def;
        if page.landscape { page.width *= 3 } else { page.height *= 3 }
        staged.sections[0].raw_stream = None;
        copy.inner.core.set_document(staged);
        copy
    }

    /// Checks a long body table's pages against Hangul 2024 (12-13, `CreatePageImage` at 96 DPI):
    /// `pages` gives each page's first and last row label, `bottoms` the y of the table's last
    /// line on each page in Hangul's image. Nothing may be painted below the body, the table's
    /// 283 HWPUNIT bottom outer margin included; continued parts open the top outer margin; the
    /// first part starts where the unsplit table does.
    fn assert_hangul_long_table(document: &Document, label: &str, pages: &[(&str, &str)], bottoms: &[f64]) {
        let section = &document.inner.core.document().sections[0];
        let body = ::rhwp::model::page::PageAreas::from_page_def(&section.section_def.page_def).body_area;
        let (body_top, body_bottom) = (f64::from(body.top) / 75.0, f64::from(body.bottom) / 75.0);
        let margin = 283.0 / 75.0;
        let layout = document.layout(PageRange(0..document.inner.core.page_count())).unwrap();
        assert_eq!(layout.pages.len(), pages.len(), "{label}");
        let unsplit_top = unsplit_on_tall_paper(document).layout(PageRange(0..1)).unwrap().pages[0].tables[0].y;
        for (index, page) in layout.pages.iter().enumerate() {
            let labels: Vec<&str> = page.text.iter().map(|run| run.text.trim())
                .filter(|text| text.starts_with('r') && text[1..].starts_with(|c: char| c.is_ascii_digit())).collect();
            assert_eq!((labels.first().copied(), labels.last().copied()), (Some(pages[index].0), Some(pages[index].1)), "{label} page {index}: {labels:?}");
            let table = page.tables[0];
            let top = if index == 0 { unsplit_top } else { body_top + margin };
            assert!((table.y - top).abs() < 0.01, "{label} page {index}: top {} != {top}", table.y);
            let bottom = table.y + table.height;
            assert!(bottom + margin <= body_bottom + 0.01, "{label} page {index}: {bottom} + margin below {body_bottom}");
            assert!((bottom - bottoms[index]).abs() < 1.0, "{label} page {index}: bottom {bottom}, Hangul {}", bottoms[index]);
            for run in &page.text {
                assert!(run.bounds.y + run.bounds.height <= body_bottom + 0.01, "{label} page {index}: {run:?}");
            }
        }
        assert!(layout.pages.last().unwrap().text.iter().any(|run| run.text == "end"), "{label}");
    }

    #[path = "../../table_split_columns_tests.rs"]
    mod split_columns;

    fn reopened(document: &Document) -> [(DocumentFormat, Document); 2] {
        FORMATS.map(|format| (format, open_document(&document.encode(format).unwrap()).unwrap()))
    }

    /// Hangul 2024's Ctrl+N,T table is saved with pageBreak="CELL" repeatHeader="1" and no title
    /// cell (12-13); Jueony's new body table is the same, live and in HWP and HWPX.
    #[test]
    fn new_body_table_splits_at_page_edge_with_repeat_and_no_title_cell() {
        use ::rhwp::model::table::TablePageBreak;
        let mut document = new_document(NewDocument::default()).unwrap();
        let at = TextPosition { paragraph: FIRST, byte: 0 };
        let address = document.insert_table_with_width(at, 3, 3, PageLength(41_952)).unwrap().table;
        let settings = |document: &Document| {
            let table = body_table(&document.inner.core, address).unwrap();
            (table.page_break, table.repeat_header, table.cells.iter().filter(|cell| cell.is_header).count())
        };
        assert_eq!(settings(&document), (TablePageBreak::RowBreak, true, 0));
        for (format, bytes) in FORMATS.into_iter().zip(encodings(&document)) {
            assert_eq!(settings(&open_document(&bytes).unwrap()), (TablePageBreak::RowBreak, true, 0), "{format:?}");
        }
        let hwpx = document.encode(DocumentFormat::Hwpx).unwrap();
        let section = ::rhwp::parser::hwpx::reader::HwpxReader::open(&hwpx).unwrap().read_file("Contents/section0.xml").unwrap();
        assert!(section.contains(r#"pageBreak="CELL" repeatHeader="1""#), "{section}");
        assert!(!section.contains(r#"header="1""#), "{section}");
    }

    /// 셀 높이를 같게 on a new body table whose rows were set to different heights works as on a
    /// table that does not split, also with a common height above the rows (the G049 product
    /// fixture); the engine's content-height plan takes a page-split table with no title cell.
    #[test]
    fn new_body_table_rows_equalize_like_an_unsplit_table() {
        for slack in [0u32, 3000] {
            let mut document = new_document(NewDocument::default()).unwrap();
            let at = TextPosition { paragraph: FIRST, byte: 0 };
            let table = document.insert_table_with_width(at, 4, 2, PageLength(24_002)).unwrap().table;
            for (row, height) in (0..4u16).zip([2900u32, 3200, 5000, 6802]) {
                let (width, _) = document.table_cell_size(table, (row, 0)).unwrap();
                document.set_table_cell_size(table, (row, 0), (width, PageLength(height))).unwrap();
            }
            let mut staged = document.inner.core.document().clone();
            if let Control::Table(model) = &mut staged.sections[0].paragraphs[0].controls[table.control] {
                model.common.height = 2900 + 3200 + 5000 + 6802 + slack;
                if let Some(raw) = model.raw_ctrl_data.get_mut(16..20) { raw.copy_from_slice(&model.common.height.to_le_bytes()); }
            }
            staged.sections[0].raw_stream = None;
            document.inner.core.set_document(staged);
            let mut copy = open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
            copy.equalize_rows(table, 2, (1, 3)).unwrap_or_else(|error| panic!("slack {slack}: {error:?}"));
            let heights: Vec<u32> = (1..4u16).map(|row| copy.table_cell_size(table, (row, 0)).unwrap().1.0).collect();
            // Rows 2-4 share their height as evenly as HWPUNITs allow.
            assert!(heights.iter().max().unwrap() - heights.iter().min().unwrap() <= 1, "slack {slack}: {heights:?}");
        }
    }

    /// The new body table's cells merge and split while it lies on one page, as before it split
    /// at a page edge; a title row, or a table running over a page, still stays out.
    #[test]
    fn new_body_table_cells_merge_and_split_on_one_page_only() {
        use crate::{TablePageBreak, TablePagination, TableStructureError};
        let mut document = new_document(NewDocument::default()).unwrap();
        let at = TextPosition { paragraph: FIRST, byte: 0 };
        let table = document.insert_table_with_width(at, 3, 3, PageLength(24_000)).unwrap().table;
        for (format, bytes) in FORMATS.into_iter().zip(encodings(&document)) {
            let mut copy = open_document(&bytes).unwrap();
            copy.merge_table_cells(table, (0, 0), (1, 1)).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            copy.split_table_cell(table, (0, 0)).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            // 셀 나누기 (the grid split) is checked by the `cell_subdivision` tests, whose seeds
            // are new body tables; the engine's grid split now takes a repeat with no title cell.
            let saved = open_document(&copy.encode(format).unwrap()).unwrap();
            let model = body_table(&saved.inner.core, table).unwrap();
            assert_eq!((model.page_break, model.repeat_header), (::rhwp::model::table::TablePageBreak::RowBreak, true), "{format:?}");

            // Typing in a merged cell and adding a row below a merged table work as on a table
            // that does not split.
            let mut merged = open_document(&bytes).unwrap();
            merged.merge_table_cells(table, (0, 0), (0, 1)).unwrap();
            let primary = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
            merged.replace_merged_primary_paragraph(primary, "", "가").unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            let saved = open_document(&merged.encode(format).unwrap()).unwrap();
            assert_eq!(saved.merged_primary_paragraph(primary).unwrap(), "가", "{format:?}");
            // A column added to the table keeps it where the unsplit table stands.
            let mut widened = open_document(&bytes).unwrap();
            widened.insert_table_column(table, 0, TableColumnSide::Right).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            let mut spanned = open_document(&bytes).unwrap();
            spanned.merge_table_cells(table, (0, 0), (0, 1)).unwrap();
            assert_eq!(spanned.edit_span_grid(table, crate::SpanGridEdit::InsertRow { index: 3 }), Ok((4, 3)), "{format:?}");
            let saved = open_document(&spanned.encode(format).unwrap()).unwrap();
            assert_eq!(body_table(&saved.inner.core, table).unwrap().row_count, 4, "{format:?}");

            let mut titled = open_document(&bytes).unwrap();
            titled.set_table_pagination(table, TablePagination { page_break: TablePageBreak::Row, header_rows: 1, repeat_header: true }).unwrap();
            assert_eq!(titled.merge_table_cells(table, (1, 0), (2, 1)), Err(TableStructureError::UnsupportedContent), "{format:?}");
        }
        let mut long = long_table(60, &[], 1);
        let address = long.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 5 }).unwrap()[0];
        assert_eq!(long.inner.core.page_count(), 2);
        assert_eq!(long.merge_table_cells(address, (0, 0), (1, 1)), Err(TableStructureError::UnsupportedContent));
    }

    /// Hangul 2024 puts rows 1-40 of this 90-row table on page 1, 41-83 on page 2 and 84-90 on
    /// page 3: a one-line row is 1282 HWPUNITs (cells store only their 282 of padding), and row
    /// 41 would end 1.9 px above the body bottom but its bottom outer margin would not fit.
    /// Jueony's own table, live and reopened, and Hangul's saved files lay out the same.
    #[test]
    fn long_body_table_splits_rows_like_hangul() {
        let pages = [("r1", "r40"), ("r41", "r83"), ("r84", "r90")];
        let bottoms = [990.0, 999.0, 256.0];
        let document = long_table(90, &[20, 47, 52], 4);
        assert_hangul_long_table(&document, "own", &pages, &bottoms);
        for (format, document) in reopened(&document) {
            assert_hangul_long_table(&document, &format!("own {format:?}"), &pages, &bottoms);
        }
        for (name, bytes) in [
            ("Hangul HWPX", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-90rows.hwpx").as_slice()),
            ("Hangul HWP", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-90rows.hwp").as_slice()),
        ] {
            assert_hangul_long_table(&open_document(bytes).unwrap(), name, &pages, &bottoms);
        }
    }

    /// A tall table just made is cut as after any later edit or reopening: the split settings go
    /// through the engine's table properties, so the section is laid out with them (an empty
    /// 90-row table at the top of a page: rows 1-50, then 51-90, live and saved).
    #[test]
    fn a_new_tall_table_is_cut_live_as_saved() {
        let rows_of = |document: &Document| -> Vec<(u16, u16)> {
            let layout = document.layout(PageRange(0..document.inner.core.page_count())).unwrap();
            layout.pages.iter().map(|page| {
                let rows: Vec<u16> = page.table_cells.iter().filter(|cell| cell.column == 0).map(|cell| cell.row).collect();
                (rows[0], *rows.last().unwrap())
            }).collect()
        };
        let mut document = new_document(NewDocument::default()).unwrap();
        document.insert_table_with_width(TextPosition { paragraph: FIRST, byte: 0 }, 90, 3, PageLength(41_952)).unwrap();
        assert_eq!(rows_of(&document), [(0, 49), (50, 89)]);
        let pages = document.layout(PageRange(0..2)).unwrap();
        for (format, reopened) in reopened(&document) {
            assert_eq!(reopened.layout(PageRange(0..2)).unwrap(), pages, "{format:?}");
        }
    }

    /// 표 만들기 taller than a page: Hangul 2024 (12-16, private COM instance with its window shown)
    /// stores the height of the table's first-page part, 64100 (rows 1-50 of 1282) for a 60×1
    /// table at the top of the page and 56408 (rows 1-44) for a 90×3 table after five lines. Jueony
    /// stores it too, wherever the table starts, and the table is cut where Hangul cuts it, live and
    /// reopened. Hangul's own HWP file of the table after text keeps row 44 whole on page 1 since
    /// `-zzi` (it was painted as a page fragment and left out of the page's cells).
    #[test]
    fn a_new_table_over_pages_stores_its_first_page_height_like_hangul() {
        let hangul = |bytes: &[u8], paragraph: usize| {
            let document = open_document(bytes).unwrap();
            let host = &document.inner.core.document().sections[0].paragraphs[paragraph];
            host.controls.iter().find_map(|control| match control { Control::Table(table) => Some(table.common.height), _ => None }).unwrap()
        };
        let cut = |document: &Document| -> Vec<(u16, u16)> {
            let layout = document.layout(PageRange(0..document.inner.core.page_count())).unwrap();
            layout.pages.iter().map(|page| {
                let rows: Vec<u16> = page.table_cells.iter().filter(|cell| cell.column == 0).map(|cell| cell.row).collect();
                (rows[0], *rows.last().unwrap())
            }).collect()
        };
        assert_eq!(hangul(include_bytes!("../../tests/fixtures/hangul-table-create-sixty-rows.hwp"), 0), 64_100);
        let ninety = open_document(include_bytes!("../../tests/fixtures/hangul-table-create-ninety-rows-after-five.hwp")).unwrap();
        assert_eq!(hangul(include_bytes!("../../tests/fixtures/hangul-table-create-ninety-rows-after-five.hwp"), 5), 56_408);
        assert_eq!(cut(&ninety), [(0, 43), (44, 89)]);
        // (Hangul's file, lines before the table, rows, columns, width, Jueony's height, cut).
        type Case<'a> = (&'a [u8], usize, u16, u16, u32, u32, [(u16, u16); 2]);
        let cases: [Case; 2] = [
            (include_bytes!("../../tests/fixtures/hangul-table-create-sixty-rows.hwpx"), 0, 60, 1, 41_954, 64_100, [(0, 49), (50, 59)]),
            (include_bytes!("../../tests/fixtures/hangul-table-create-ninety-rows-after-five.hwpx"), 5, 90, 3, 41_952, 56_408, [(0, 43), (44, 89)]),
        ];
        for (bytes, lines, rows, columns, width, height, pages) in cases {
            assert_eq!(hangul(bytes, lines), height);
            assert_eq!(cut(&open_document(bytes).unwrap()), pages);
            let mut document = new_document(NewDocument::default()).unwrap();
            let core = &mut document.inner.core;
            for line in 1..=lines {
                core.insert_text_native(0, line - 1, 0, &format!("before {line}")).unwrap();
                core.split_paragraph_native(0, line - 1, 8, None).unwrap();
            }
            let at = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: lines }, byte: 0 };
            let created = document.insert_table_with_width(at, rows, columns, PageLength(width)).unwrap();
            let table = body_table(&document.inner.core, created.table).unwrap();
            assert_eq!((table.row_count, table.common.height), (rows, height), "{rows} rows");
            assert_eq!(table.raw_ctrl_data.get(16..20).map(|raw| u32::from_le_bytes(raw.try_into().unwrap())), Some(height));
            assert_eq!(cut(&document), pages);
            for (format, reopened) in reopened(&document) {
                assert_eq!(body_table(&reopened.inner.core, created.table).unwrap().common.height, height, "{format:?}");
                assert_eq!(cut(&reopened), pages, "{rows} rows {format:?}");
            }
        }
        // A row added to a full page's table: Hangul (12-16) stored 64100 again for 40 + 20 rows.
        // Jueony now stores the first page's 50 rows too (12-17), cut and reopened alike.
        let mut document = new_document(NewDocument::default()).unwrap();
        let created = document.insert_table_with_width(TextPosition { paragraph: FIRST, byte: 0 }, 40, 2, PageLength(41_954)).unwrap();
        for row in 40..60 {
            document.insert_table_row(created.table, row).unwrap();
        }
        let table = body_table(&document.inner.core, created.table).unwrap();
        assert_eq!((table.row_count, table.common.height), (60, 64_100));
        assert_eq!(cut(&document), [(0, 49), (50, 59)]);
        for (format, reopened) in reopened(&document) {
            assert_eq!(body_table(&reopened.inner.core, created.table).unwrap().common.height, 64_100, "{format:?}");
            assert_eq!(cut(&reopened), [(0, 49), (50, 59)], "{format:?}");
        }
        // Rows added to a table after five lines: the first page holds rows 1-44 as in Hangul's
        // 표 만들기, so 40 + 20 rows store 56408, cut and reopened alike (12-17).
        let mut document = new_document(NewDocument::default()).unwrap();
        let core = &mut document.inner.core;
        for line in 1..=5 {
            core.insert_text_native(0, line - 1, 0, &format!("before {line}")).unwrap();
            core.split_paragraph_native(0, line - 1, 8, None).unwrap();
        }
        let at = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 5 }, byte: 0 };
        let created = document.insert_table_with_width(at, 40, 2, PageLength(41_954)).unwrap();
        for row in 40..60 {
            document.insert_table_row(created.table, row).unwrap();
        }
        let table = body_table(&document.inner.core, created.table).unwrap();
        assert_eq!((table.row_count, table.common.height), (60, 56_408));
        assert_eq!(cut(&document), [(0, 43), (44, 59)]);
        for (format, reopened) in reopened(&document) {
            assert_eq!(body_table(&reopened.inner.core, created.table).unwrap().common.height, 56_408, "{format:?}");
            assert_eq!(cut(&reopened), [(0, 43), (44, 59)], "{format:?}");
        }
        // A row added to a table on one page still stores all its rows.
        let mut document = new_document(NewDocument::default()).unwrap();
        let created = document.insert_table_with_width(TextPosition { paragraph: FIRST, byte: 0 }, 40, 2, PageLength(41_954)).unwrap();
        document.insert_table_row(created.table, 40).unwrap();
        assert_eq!(body_table(&document.inner.core, created.table).unwrap().common.height, 41 * 1282);

        // 표 붙이기 of Hangul's own two 30-row tables (its 60×2 table cut at row 31, the second table
        // in the next paragraph, no empty paragraph between): Hangul stored
        // the joined table 64100 tall, rows 1-50 on page 1 (12-16). Jueony joins them the same.
        let joined_by_hangul = open_document(include_bytes!("../../tests/fixtures/hangul-table-join-thirty-thirty.hwp")).unwrap();
        assert_eq!(hangul(include_bytes!("../../tests/fixtures/hangul-table-join-thirty-thirty.hwp"), 0), 64_100);
        assert_eq!(cut(&joined_by_hangul), [(0, 49), (50, 59)]);
        let mut document = open_document(include_bytes!("../../tests/fixtures/hangul-table-split-sixty-at-thirty-one.hwp")).unwrap();
        let front = document.tables_in_paragraph(FIRST).unwrap()[0];
        let rear = document.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 1 }).unwrap()[0];
        assert!(document.can_join_table_with_next(front, rear));
        document.join_table_with_next(front, rear).unwrap();
        let table = body_table(&document.inner.core, front).unwrap();
        assert_eq!((table.row_count, table.col_count, table.common.height), (60, 2, 64_100));
        assert_eq!(cut(&document), [(0, 49), (50, 59)]);
        for (format, reopened) in reopened(&document) {
            assert_eq!(body_table(&reopened.inner.core, front).unwrap().common.height, 64_100, "{format:?}");
            assert_eq!(cut(&reopened), [(0, 49), (50, 59)], "{format:?}");
        }

        // A table on one page keeps the height of all its rows.
        let mut document = new_document(NewDocument::default()).unwrap();
        let created = document.insert_table_with_width(TextPosition { paragraph: FIRST, byte: 0 }, 40, 2, PageLength(41_954)).unwrap();
        assert_eq!(body_table(&document.inner.core, created.table).unwrap().common.height, 40 * 1282);
    }

    /// Tables with merged cells over pages: Hangul 2024 (12-17, private COM instance) made a 60×2
    /// table after two lines and a 90×3 one after five, merged three rows of the first column
    /// inside the first page (rows 11-13) or ten rows over its cut (46-55 and 41-50), and saved
    /// 61536 (48 rows) and 56408 (44 rows), as without the merge. Jueony merges cells of a table
    /// on one page only, but 표 나누기 of such a table read from a file leaves its first part
    /// running over the page: it now stores that part's first-page rows too (it stored all the
    /// rows), and the table is cut after row 48 live and read back from HWP and HWPX.
    #[test]
    fn a_table_with_merged_cells_over_pages_stores_its_first_page_height_like_hangul() {
        let cut = |document: &Document, table: TableAddress| -> Vec<(u16, u16)> {
            let layout = document.layout(PageRange(0..document.inner.core.page_count())).unwrap();
            layout.pages.iter().filter_map(|page| {
                let rows: Vec<u16> = page.table_cells.iter()
                    .filter(|cell| cell.table == table && cell.column == 1).map(|cell| cell.row).collect();
                Some((*rows.first()?, *rows.last()?))
            }).collect()
        };
        let height = |document: &Document, table: TableAddress| body_table(&document.inner.core, table).unwrap().common.height;
        for merged in [(10u16, 12u16), (45, 54)] {
            let mut document = new_document(NewDocument::default()).unwrap();
            let core = &mut document.inner.core;
            for line in 1..=2 {
                core.insert_text_native(0, line - 1, 0, &format!("before {line}")).unwrap();
                core.split_paragraph_native(0, line - 1, 8, None).unwrap();
            }
            let at = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 2 }, byte: 0 };
            let created = document.insert_table_with_width(at, 60, 2, PageLength(41_954)).unwrap();
            let table = created.table;
            assert_eq!(height(&document, table), 61_536, "Hangul's height without the merge");
            // The merge as Hangul's file holds it (Jueony refuses it on a table over pages).
            document.inner.core.merge_table_cells_native(0, 2, table.control, merged.0, 0, merged.1, 0).unwrap();
            for (format, mut opened) in reopened(&document) {
                let front = opened.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 2 }).unwrap()[0];
                assert!(body_table(&opened.inner.core, front).unwrap().cells.iter().any(|cell| cell.row_span == merged.1 - merged.0 + 1));
                assert_eq!(cut(&opened, front), [(0, 47), (48, 59)], "{merged:?} {format:?}");
                let rear = opened.split_table_at_row(front, 56).unwrap();
                assert_eq!(height(&opened, front), 61_536, "{merged:?} {format:?}");
                assert_eq!(cut(&opened, front), [(0, 47), (48, 55)], "{merged:?} {format:?}");
                for (again_format, again) in reopened(&opened) {
                    assert_eq!(height(&again, front), 61_536, "{merged:?} {format:?} {again_format:?}");
                    assert_eq!(cut(&again, front), [(0, 47), (48, 55)], "{merged:?} {format:?} {again_format:?}");
                    assert_eq!(cut(&again, rear), cut(&opened, rear), "{merged:?} {format:?} {again_format:?}");
                }
            }
        }

        // 표 붙이기 after text: a 60×2 table after five lines split at row 31 and joined again
        // stores its 44 first-page rows (56408) as 표 만들기 does, cut alike live and read back.
        let mut document = new_document(NewDocument::default()).unwrap();
        let core = &mut document.inner.core;
        for line in 1..=5 {
            core.insert_text_native(0, line - 1, 0, &format!("before {line}")).unwrap();
            core.split_paragraph_native(0, line - 1, 8, None).unwrap();
        }
        let at = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 5 }, byte: 0 };
        document.insert_table_with_width(at, 60, 2, PageLength(41_954)).unwrap();
        for (format, mut opened) in reopened(&document) {
            let front = opened.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 5 }).unwrap()[0];
            let rear = opened.split_table_at_row(front, 30).unwrap();
            opened.join_table_with_next(front, rear).unwrap();
            assert_eq!(height(&opened, front), 56_408, "{format:?}");
            assert_eq!(cut(&opened, front), [(0, 43), (44, 59)], "{format:?}");
            for (again_format, again) in reopened(&opened) {
                assert_eq!(height(&again, front), 56_408, "{format:?} {again_format:?}");
                assert_eq!(cut(&again, front), [(0, 43), (44, 59)], "{format:?} {again_format:?}");
            }
        }
    }

    /// 표 만들기 taller than a page: Hangul 2024 (COM, 12-13) made a 90×3 table after five lines
    /// at once over two pages, rows 1-44 on page 1 and 45-90 on page 2, the table's last line at
    /// y 995 and 922 in its 96 DPI page images. Jueony makes the same table, splits it the same
    /// way and paints nothing below the body, live and saved. A table whose parts the engine
    /// would paint outside the body (a body of one row, `rejects_invalid_width_and_rolls_back_a_too_tall_table`)
    /// is still refused.
    #[test]
    fn a_new_table_taller_than_a_page_is_made_over_pages_like_hangul() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let core = &mut document.inner.core;
        for line in 1..=5 {
            core.insert_text_native(0, line - 1, 0, &format!("before {line}")).unwrap();
            core.split_paragraph_native(0, line - 1, 8, None).unwrap();
        }
        let at = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 5 }, byte: 0 };
        let created = document.insert_table_with_width(at, 90, 3, PageLength(41_952)).unwrap();
        assert_eq!((created.rows, created.columns), (90, 3));
        assert_eq!(document.inner.core.page_count(), 2);
        let address = created.table;
        for row in 0..90u16 {
            let cell = CellParagraph { table: address, row, column: 0, paragraph: 0 };
            document.replace_cell_text(crate::CellTextRange { paragraph: cell, bytes: 0..0 }, &format!("r{}", row + 1)).unwrap();
        }
        let last = document.inner.core.document().sections[0].paragraphs.len() - 1;
        document.inner.core.insert_text_native(0, last, 0, "end").unwrap();
        let pages = [("r1", "r44"), ("r45", "r90")];
        let bottoms = [995.0, 922.0];
        assert_hangul_long_table(&document, "new", &pages, &bottoms);
        for (format, reopened) in reopened(&document) {
            assert_hangul_long_table(&reopened, &format!("new {format:?}"), &pages, &bottoms);
            let table = body_table(&reopened.inner.core, address).unwrap();
            assert_eq!((table.row_count, table.col_count, table.page_break, table.repeat_header),
                (90, 3, ::rhwp::model::table::TablePageBreak::RowBreak, true), "{format:?}");
        }

        // 글자처럼 취급 and 표 위치 are proven on one page only: such a tall table is refused.
        let mut blank = new_document(NewDocument::default()).unwrap();
        let before = encodings(&blank);
        let at = TextPosition { paragraph: FIRST, byte: 0 };
        for layout in [
            TableCreationLayout { treat_as_char: true, ..TableCreationLayout::default() },
            TableCreationLayout { position: Some([1, 0, 0]), ..TableCreationLayout::default() },
        ] {
            assert_eq!(blank.insert_table_with_layout(at, 90, 3, PageLength(41_952), layout), Err(TableCreationError::WouldChangeLayout));
            assert_eq!(encodings(&blank), before);
        }
        assert!(blank.insert_table_with_layout(at, 90, 3, PageLength(41_952), TableCreationLayout::default()).is_ok());
    }

    /// A ten-line row at the page edge: Hangul 2024 splits it by lines, keeping on page 1 as
    /// many lines as fit with the row's bottom padding and the table's bottom margin, the last
    /// line's spacing not counted (six lines here, five when a blank line precedes the table).
    #[test]
    fn long_body_table_splits_a_tall_row_by_lines_like_hangul() {
        let pages = [("r1", "r38 line 6"), ("r38 line 7", "r60")];
        let bottoms = [999.0, 593.0];
        let document = long_table(60, &[38], 10);
        assert_hangul_long_table(&document, "own", &pages, &bottoms);
        for (format, document) in reopened(&document) {
            assert_hangul_long_table(&document, &format!("own {format:?}"), &pages, &bottoms);
        }
        for (name, bytes) in [
            ("Hangul HWPX", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-row.hwpx").as_slice()),
            ("Hangul HWP", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-row.hwp").as_slice()),
        ] {
            assert_hangul_long_table(&open_document(bytes).unwrap(), name, &pages, &bottoms);
        }
        let blank = open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-split-row-after-blank.hwpx")).unwrap();
        let layout = blank.layout(PageRange(0..2)).unwrap();
        let last = |page: &crate::Page| page.text.iter().filter(|run| run.text.starts_with("r38")).map(|run| run.text.clone()).last();
        assert_eq!((last(&layout.pages[0]), layout.pages[1].text.iter().find(|run| run.text.starts_with("r38")).map(|run| run.text.clone())),
            (Some("r38 line 5".to_owned()), Some("r38 line 6".to_owned())));
        let table = layout.pages[0].tables[0];
        assert!((table.y + table.height - 999.0).abs() < 1.0, "{table:?}");
    }

    /// `long_table` set to 나누지 않음 through 표 속성 (no title rows, no repeat) with `after`
    /// more lines ("after 1", ...) after "end".
    fn unsplit_long_table(rows: u16, after: usize) -> Document {
        let mut document = long_table(rows, &[], 1);
        let address = document.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 5 }).unwrap()[0];
        let none = crate::TablePagination { page_break: crate::TablePageBreak::None, header_rows: 0, repeat_header: false };
        document.set_table_pagination(address, none).unwrap();
        let core = &mut document.inner.core;
        for line in 1..=after {
            let last = core.document().sections[0].paragraphs.len() - 1;
            let at = if line == 1 { "end".len() } else { format!("after {}", line - 1).len() };
            core.split_paragraph_native(0, last, at, None).unwrap();
            core.insert_text_native(0, last + 1, 0, &format!("after {line}")).unwrap();
        }
        document
    }

    /// Checks an unsplit table taller than the body against Hangul 2024 (12-14, `GetPageText` and
    /// `CreatePageImage` at 96 DPI): `pages` gives each page's first and last body line, `None`
    /// for the page the table takes. Hangul does not split the table: it stands whole at the top
    /// of the page after its anchor line, below its 283 HWPUNIT top outer margin, every one of its
    /// `rows` rows 1282 HWPUNITs high, and runs past the body; that page holds nothing else. The
    /// empty anchor line keeps its line on the page before, so "end" follows one empty line.
    fn assert_hangul_unsplit_long_table(document: &Document, label: &str, rows: u16, pages: &[Option<(&str, &str)>]) {
        let section = &document.inner.core.document().sections[0];
        let body = ::rhwp::model::page::PageAreas::from_page_def(&section.section_def.page_def).body_area;
        let (body_top, body_bottom) = (f64::from(body.top) / 75.0, f64::from(body.bottom) / 75.0);
        let line = 1600.0 / 75.0;
        let layout = document.layout(PageRange(0..document.inner.core.page_count())).unwrap();
        let lines = |page: &crate::Page| -> Vec<(String, f64)> {
            page.text.iter().filter(|run| ["before", "end", "after"].iter().any(|word| run.text.trim().starts_with(word)))
                .map(|run| (run.text.trim().to_owned(), run.bounds.y)).collect()
        };
        let summary: Vec<String> = layout.pages.iter().map(|page| {
            let lines = lines(page);
            format!("tables {:?} cells {} lines {:?}..{:?}", page.tables, page.table_cells.len(), lines.first(), lines.last())
        }).collect();
        assert_eq!(layout.pages.len(), pages.len(), "{label}: {summary:#?}");
        for (index, (page, expected)) in layout.pages.iter().zip(pages).enumerate() {
            let lines = lines(page);
            match expected {
                Some((first, last)) => {
                    assert!(page.tables.is_empty(), "{label} page {index}: {summary:#?}");
                    assert_eq!((lines.first().map(|line| line.0.as_str()), lines.last().map(|line| line.0.as_str())),
                        (Some(*first), Some(*last)), "{label} page {index}: {summary:#?}");
                    for (text, y) in &lines {
                        assert!(*y + line <= body_bottom + 0.5, "{label} page {index}: {text} at {y}");
                    }
                }
                None => {
                    assert!(lines.is_empty(), "{label} page {index}: {lines:?}");
                    let [table] = page.tables.as_slice() else { panic!("{label} page {index}: {summary:#?}") };
                    assert!((table.y - (body_top + 283.0 / 75.0)).abs() < 0.01, "{label} page {index}: {table:?}");
                    assert!((table.height - f64::from(rows) * 1282.0 / 75.0).abs() < 0.5, "{label} page {index}: {table:?}");
                    assert!(table.y + table.height > body_bottom, "{label} page {index}: {table:?}");
                    let labels: Vec<&str> = page.text.iter().map(|run| run.text.trim()).filter(|text| text.starts_with('r')).collect();
                    assert_eq!(labels.first().copied(), Some("r1"), "{label} page {index}");
                }
            }
        }
        // The empty anchor line stays before "end" on the page before the table.
        let first = &layout.pages[0];
        let lines0 = lines(first);
        let end = lines0.iter().position(|(text, _)| text == "end").unwrap_or_else(|| panic!("{label}: {lines0:?}"));
        let previous = if end == 0 { body_top } else { lines0[end - 1].1 + line };
        assert!((lines0[end].1 - previous - line).abs() < 0.5, "{label}: {lines0:?}");
    }

    /// 나누지 않음 table taller than a page: Hangul 2024 (12-14, private COM instance) put a
    /// 90-row table after five lines whole on page 2, overflowing the paper, and kept the empty
    /// anchor line, "end" and "after 1".."after 34" on page 1; "after 35".."after 60" went to
    /// page 3. At the top of the document the table moved to page 2 just the same. A 53-row table
    /// (taller than the body, shorter than the paper) behaved the same. Jueony's own documents,
    /// live and reopened, and Hangul's saved files lay out so.
    #[test]
    fn unsplit_table_taller_than_the_body_moves_whole_to_the_next_page_like_hangul() {
        let pages = [Some(("before 1", "after 34")), None, Some(("after 35", "after 60"))];
        let document = unsplit_long_table(90, 60);
        assert_hangul_unsplit_long_table(&document, "own", 90, &pages);
        for (format, document) in reopened(&document) {
            assert_hangul_unsplit_long_table(&document, &format!("own {format:?}"), 90, &pages);
        }
        for (name, bytes) in [
            ("Hangul HWPX", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-90rows.hwpx").as_slice()),
            ("Hangul HWP", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-90rows.hwp").as_slice()),
        ] {
            assert_hangul_unsplit_long_table(&open_document(bytes).unwrap(), name, 90, &pages);
        }
        let short = open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-53rows.hwpx")).unwrap();
        assert_hangul_unsplit_long_table(&short, "Hangul 53 rows", 53, &[Some(("before 1", "after 34")), None, Some(("after 35", "after 40"))]);
        let top = open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-90rows-top.hwpx")).unwrap();
        assert_hangul_unsplit_long_table(&top, "Hangul at top", 90, &[Some(("end", "after 5")), None]);
        for (format, reopened) in reopened(&top) {
            assert_hangul_unsplit_long_table(&reopened, &format!("Hangul at top {format:?}"), 90, &[Some(("end", "after 5")), None]);
        }
    }

    /// An unsplit table that fits on a page stays where it was before (12-14): a 30-row table
    /// after five lines stands on page 1 below them, "end" after it.
    #[test]
    fn unsplit_table_that_fits_stays_in_place() {
        let document = unsplit_long_table(30, 0);
        let layout = document.layout(PageRange(0..document.inner.core.page_count())).unwrap();
        assert_eq!(layout.pages.len(), 1);
        let page = &layout.pages[0];
        let [table] = page.tables.as_slice() else { panic!("{:?}", page.tables) };
        let before = page.text.iter().find(|run| run.text == "before 5").unwrap();
        let end = page.text.iter().find(|run| run.text == "end").unwrap();
        assert!(before.bounds.y < table.y && table.y + table.height < end.bounds.y, "{table:?} {before:?} {end:?}");
    }

    /// Two unsplit tables taller than the body one after the other each take a page of their own
    /// (Hangul 2024 not measured for this; the engine must not stack them at one page top).
    #[test]
    fn two_unsplit_tables_taller_than_the_body_do_not_share_a_page() {
        let mut document = unsplit_long_table(60, 0);
        let mut staged = document.inner.core.document().clone();
        let host = staged.sections[0].paragraphs[5].clone();
        staged.sections[0].paragraphs.insert(6, host);
        staged.sections[0].raw_stream = None;
        document.inner.core.set_document(staged);
        let layout = document.layout(PageRange(0..document.inner.core.page_count())).unwrap();
        let tables: Vec<usize> = layout.pages.iter().map(|page| page.tables.len()).collect();
        assert_eq!(tables.iter().filter(|count| **count == 1).count(), 2, "{tables:?}");
        assert!(tables.iter().all(|count| *count <= 1), "{tables:?}");
        assert!(layout.pages.iter().any(|page| page.text.iter().any(|run| run.text == "end")));
    }

    /// Text before the table in its anchor paragraph and a bottom caption (Hangul 2024, 12-14,
    /// 90 rows after five lines, 60 lines after "end"): the table still moves whole to page 2
    /// below its top outer margin. "lead" stands where the empty anchor line stood, one line
    /// above "end"; the caption hangs below the table, past the paper.
    #[test]
    fn unsplit_table_taller_than_the_body_with_text_before_it_or_a_caption_moves_like_hangul() {
        let pages = [Some(("before 1", "after 34")), None, Some(("after 35", "after 60"))];
        let lead_at_anchor = |document: &Document, label: &str| {
            let page = &document.layout(PageRange(0..1)).unwrap().pages[0];
            let y = |text: &str| page.text.iter().find(|run| run.text.trim() == text)
                .unwrap_or_else(|| panic!("{label}: no {text}")).bounds.y;
            assert!((y("lead") - y("before 5") - 1600.0 / 75.0).abs() < 0.5, "{label}");
            assert!((y("end") - y("lead") - 1600.0 / 75.0).abs() < 0.5, "{label}");
        };
        let hangul = open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-90rows-lead.hwpx")).unwrap();
        let mut own = unsplit_long_table(90, 60);
        own.inner.core.insert_text_native(0, 5, 0, "lead").unwrap();
        assert!(own.inner.core.document().sections[0].paragraphs[5].text.starts_with("lead"));
        for (label, document) in [("Hangul lead", hangul), ("own lead", own)] {
            assert_hangul_unsplit_long_table(&document, label, 90, &pages);
            lead_at_anchor(&document, label);
            for (format, reopened) in reopened(&document) {
                assert_hangul_unsplit_long_table(&reopened, &format!("{label} {format:?}"), 90, &pages);
                lead_at_anchor(&reopened, &format!("{label} {format:?}"));
            }
        }
        let caption = open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-90rows-caption.hwpx")).unwrap();
        assert_hangul_unsplit_long_table(&caption, "Hangul caption", 90, &pages);
        for (format, reopened) in reopened(&caption) {
            assert_hangul_unsplit_long_table(&reopened, &format!("Hangul caption {format:?}"), 90, &pages);
        }
    }

    /// `unsplit_long_table` with 쪽 영역 안으로 제한 off (표 속성's 위치, paragraph relative like
    /// Hangul's COM run).
    fn flow_off_long_table(rows: u16, after: usize) -> Document {
        let mut document = unsplit_long_table(rows, after);
        let address = document.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 5 }).unwrap()[0];
        let mut position = document.table_position(address).unwrap();
        position.restrict_in_page = false;
        position.horz_relative = 3;
        assert!(document.set_table_position(address, position).unwrap());
        document
    }

    /// Checks an unsplit table taller than the body with 쪽 영역 안으로 제한 off against Hangul 2024
    /// (12-14, `GetPageText` and `CreatePageImage` at 96 DPI). `pages` gives each page's first
    /// and last body line (`None` for none) and whether it holds the table. Hangul does not split
    /// or move the table: it stands whole at its anchor, below the line before it (or the body
    /// top) and its 283 HWPUNIT top outer margin, every row 1282 HWPUNITs high, and runs past the
    /// paper. Nothing else is on that page after it; the next page starts at the body top.
    fn assert_hangul_flow_off_long_table(document: &Document, label: &str, rows: u16, pages: &[(Option<(&str, &str)>, bool)], exact: bool) {
        let section = &document.inner.core.document().sections[0];
        let body = ::rhwp::model::page::PageAreas::from_page_def(&section.section_def.page_def).body_area;
        let (body_top, body_bottom) = (f64::from(body.top) / 75.0, f64::from(body.bottom) / 75.0);
        let line = 1600.0 / 75.0;
        let layout = document.layout(PageRange(0..document.inner.core.page_count())).unwrap();
        let lines = |page: &crate::Page| -> Vec<(String, f64)> {
            page.text.iter().filter(|run| ["before", "end", "after", "lead", "trail"].iter().any(|word| run.text.trim().starts_with(word)))
                .map(|run| (run.text.trim().to_owned(), run.bounds.y)).collect()
        };
        let summary: Vec<String> = layout.pages.iter().map(|page| {
            let lines = lines(page);
            format!("tables {:?} lines {:?}..{:?}", page.tables, lines.first(), lines.last())
        }).collect();
        if exact {
            assert_eq!(layout.pages.len(), pages.len(), "{label}: {summary:#?}");
        } else {
            assert!(layout.pages.len() >= pages.len(), "{label}: {summary:#?}");
        }
        let mut after_table = false;
        for (index, (page, (expected, holds_table))) in layout.pages.iter().zip(pages).enumerate() {
            let lines = lines(page);
            assert_eq!((lines.first().map(|line| line.0.as_str()), lines.last().map(|line| line.0.as_str())),
                (expected.map(|pair| pair.0), expected.map(|pair| pair.1)), "{label} page {index}: {summary:#?}");
            for (text, y) in &lines {
                assert!(*y + line <= body_bottom + 0.5, "{label} page {index}: {text} at {y}");
            }
            if let (true, Some(first)) = (after_table, lines.first()) {
                assert!((first.1 - body_top).abs() < 0.5, "{label} page {index}: {summary:#?}");
            }
            after_table = *holds_table;
            if *holds_table {
                let [table] = page.tables.as_slice() else { panic!("{label} page {index}: {summary:#?}") };
                let above = lines.last().map_or(body_top, |(_, y)| y + line);
                assert!((table.y - (above + 283.0 / 75.0)).abs() < 0.5, "{label} page {index}: {table:?} {summary:#?}");
                assert!((table.height - f64::from(rows) * 1282.0 / 75.0).abs() < 0.5, "{label} page {index}: {table:?}");
                assert!(table.y + table.height > page.size.height, "{label} page {index}: {table:?}");
                let labels: Vec<&str> = page.text.iter().map(|run| run.text.trim()).filter(|text| text.starts_with('r')).collect();
                assert_eq!(labels.first().copied(), Some("r1"), "{label} page {index}");
            } else {
                assert!(page.tables.is_empty(), "{label} page {index}: {summary:#?}");
            }
        }
    }

    /// 나누지 않음 table taller than a page with 쪽 영역 안으로 제한 off: Hangul 2024 (12-14, private
    /// COM instances) kept a 90-row table whole at its anchor after 30 lines, cut off by the paper,
    /// and started "end" at the top of page 2 ("after 40" ends it, "after 41".."after 60" on page
    /// 3). After 40 lines (the anchor on the page's last line), at the top of the document, and with
    /// only the empty end paragraph after the table (it opens page 2 on its own) it did the same;
    /// a 53-row table too. Hangul's saved files and Jueony's own documents, live and reopened, lay
    /// out so. With "lead" before the table in its anchor paragraph, "lead" opened page 2 above
    /// "end"; Hangul's saved file of that case keeps its line positions without the "lead" line on
    /// page 2 (it saves "after 40" on page 2 and "after 41" at a page top), but Hangul reopens it
    /// as it made it (12-15: page 2 ends at "after 39", page 3 holds "after 40".."after 60"), and
    /// so does the engine, which passes over that one saved page top.
    #[test]
    fn unsplit_flow_off_table_taller_than_the_body_stays_at_its_anchor_like_hangul() {
        let fixture = |name: &str| -> &'static [u8] {
            match name {
                "mid" => include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-flow0-mid.hwpx"),
                "mid hwp" => include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-flow0-mid.hwp"),
                "bottom" => include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-flow0-bottom.hwpx"),
                "top" => include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-flow0-top.hwpx"),
                "empty end" => include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-flow0-empty-end.hwpx"),
                _ => include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-flow0-lead.hwpx"),
            }
        };
        let mid = [(Some(("before 1", "before 30")), true), (Some(("end", "after 40")), false), (Some(("after 41", "after 60")), false)];
        let lead = [(Some(("before 1", "before 5")), true), (Some(("lead", "after 39")), false), (Some(("after 40", "after 60")), false)];
        let cases: [(&str, &[(Option<(&str, &str)>, bool)], bool); 6] = [
            ("mid", &mid, true),
            ("mid hwp", &mid, true),
            ("bottom", &[(Some(("before 1", "before 40")), true), (Some(("end", "after 5")), false)], true),
            ("top", &[(None, true), (Some(("end", "after 5")), false)], true),
            ("empty end", &[(Some(("before 1", "before 1")), true), (None, false)], true),
            ("lead", &lead, true),
        ];
        for (name, pages, exact) in cases {
            let document = open_document(fixture(name)).unwrap();
            assert_hangul_flow_off_long_table(&document, &format!("Hangul {name}"), 90, pages, exact);
            for (format, reopened) in reopened(&document) {
                assert_hangul_flow_off_long_table(&reopened, &format!("Hangul {name} {format:?}"), 90, pages, exact);
            }
        }
        let own = flow_off_long_table(90, 60);
        let pages = [(Some(("before 1", "before 5")), true), (Some(("end", "after 40")), false), (Some(("after 41", "after 60")), false)];
        assert_hangul_flow_off_long_table(&own, "own", 90, &pages, true);
        for (format, reopened) in reopened(&own) {
            assert_hangul_flow_off_long_table(&reopened, &format!("own {format:?}"), 90, &pages, true);
        }
        let mut lead = flow_off_long_table(90, 60);
        lead.inner.core.insert_text_native(0, 5, 0, "lead").unwrap();
        assert!(lead.inner.core.document().sections[0].paragraphs[5].text.starts_with("lead"));
        let pages = [(Some(("before 1", "before 5")), true), (Some(("lead", "after 39")), false), (Some(("after 40", "after 60")), false)];
        assert_hangul_flow_off_long_table(&lead, "own lead", 90, &pages, true);
        for (format, reopened) in reopened(&lead) {
            assert_hangul_flow_off_long_table(&reopened, &format!("own lead {format:?}"), 90, &pages, true);
        }
        let short = flow_off_long_table(53, 60);
        assert_hangul_flow_off_long_table(&short, "own 53 rows", 53,
            &[(Some(("before 1", "before 5")), true), (Some(("end", "after 40")), false), (Some(("after 41", "after 60")), false)], true);
    }

    /// The text of `page` outside the table's row labels: text, left and top.
    fn words(page: &crate::Page) -> Vec<(String, f64, f64)> {
        page.text.iter().map(|run| (run.text.trim().to_owned(), run.bounds.x, run.bounds.y))
            .filter(|(text, _, _)| !text.is_empty() && !(text.starts_with('r') && text[1..].starts_with(|c: char| c.is_ascii_digit())))
            .collect()
    }

    /// The first and last body line ("before N", "lead…", "trail", "end", "after N") among `words`.
    fn line_span(words: &[(String, f64, f64)]) -> (Option<&str>, Option<&str>) {
        let lines: Vec<&str> = words.iter().map(|word| word.0.as_str())
            .filter(|text| ["before", "lead", "trail", "end", "after"].iter().any(|word| text.starts_with(word))).collect();
        (lines.first().copied(), lines.last().copied())
    }

    /// The top and bottom of the first section's body, in page pixels.
    fn body_edges(document: &Document) -> (f64, f64) {
        let section = &document.inner.core.document().sections[0];
        let body = ::rhwp::model::page::PageAreas::from_page_def(&section.section_def.page_def).body_area;
        (f64::from(body.top) / 75.0, f64::from(body.bottom) / 75.0)
    }

    /// Text after the table in its anchor paragraph, alone ("trail") or with text before it
    /// ("lead" and "trail"): Hangul 2024 (12-15, private COM instances, 90 rows after five lines,
    /// 60 lines after "end") shows it on the anchor line, one line above "end", like text before
    /// the table, and moves the table whole to page 2.
    #[test]
    fn unsplit_table_taller_than_the_body_with_text_after_it_moves_like_hangul() {
        let pages = [Some(("before 1", "after 34")), None, Some(("after 35", "after 60"))];
        let fixtures: [(&str, &[u8]); 2] = [
            ("trail", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-90rows-trail.hwpx")),
            ("lead trail", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-90rows-lead-trail.hwpx")),
        ];
        let check = |document: &Document, label: &str| {
            assert_hangul_unsplit_long_table(document, label, 90, &pages);
            let page = &document.layout(PageRange(0..1)).unwrap().pages[0];
            let y = |word: &str| page.text.iter().find(|run| run.text.contains(word))
                .unwrap_or_else(|| panic!("{label}: no {word}")).bounds.y;
            assert!((y("trail") - y("before 5") - 1600.0 / 75.0).abs() < 0.5, "{label}");
            assert!((y("end") - y("trail") - 1600.0 / 75.0).abs() < 0.5, "{label}");
        };
        for (name, bytes) in fixtures {
            let document = open_document(bytes).unwrap();
            check(&document, name);
            for (format, reopened) in reopened(&document) {
                check(&reopened, &format!("{name} {format:?}"));
            }
        }
    }

    /// Captions above and beside the table (Hangul 2024, 12-15): the table still moves whole to
    /// page 2. A top caption stands at the body top below the table's top outer margin (283) and
    /// the table starts below it by the caption's line (1000) and gap (850). Left and right
    /// captions stand at the table's top, a left one moving the table right by its width (8504)
    /// and gap.
    #[test]
    fn unsplit_table_taller_than_the_body_with_a_top_or_side_caption_moves_like_hangul() {
        let fixtures: [(&str, &[u8], f64, f64); 3] = [
            ("top", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-90rows-caption-top.hwpx"), 1850.0 / 75.0, 0.0),
            ("left", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-90rows-caption-left.hwpx"), 0.0, 9354.0 / 75.0),
            ("right", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-90rows-caption-right.hwpx"), 0.0, 0.0),
        ];
        for (name, bytes, down, right) in fixtures {
            let check = |document: &Document, label: &str| {
                let (body_top, body_bottom) = body_edges(document);
                let layout = document.layout(PageRange(0..document.inner.core.page_count())).unwrap();
                let summary: Vec<String> = layout.pages.iter().map(|page| format!("tables {:?} {:?}", page.tables, line_span(&words(page)))).collect();
                assert_eq!(layout.pages.len(), 3, "{label}: {summary:#?}");
                let first = words(&layout.pages[0]);
                assert_eq!(line_span(&first), (Some("before 1"), Some("after 34")), "{label}: {summary:#?}");
                assert_eq!(line_span(&words(&layout.pages[2])), (Some("after 35"), Some("after 60")), "{label}: {summary:#?}");
                assert!(layout.pages[0].tables.is_empty() && layout.pages[2].tables.is_empty(), "{label}: {summary:#?}");
                let [table] = layout.pages[1].tables.as_slice() else { panic!("{label}: {summary:#?}") };
                let on_table_page = words(&layout.pages[1]);
                assert_eq!(line_span(&on_table_page), (None, None), "{label}: {summary:#?}");
                let top = body_top + 283.0 / 75.0;
                assert!((table.y - (top + down)).abs() < 0.5, "{label}: {table:?}");
                assert!((table.x - (first[0].1 + 283.0 / 75.0 + right)).abs() < 0.5, "{label}: {table:?}");
                assert!((table.height - 90.0 * 1282.0 / 75.0).abs() < 0.5, "{label}: {table:?}");
                assert!(table.y + table.height > body_bottom, "{label}: {table:?}");
                let caption = on_table_page.iter().find(|word| word.0.contains("cap")).unwrap_or_else(|| panic!("{label}: {on_table_page:?}"));
                assert!((caption.2 - top).abs() < 1.0, "{label}: {caption:?}");
            };
            let document = open_document(bytes).unwrap();
            check(&document, name);
            for (format, reopened) in reopened(&document) {
                check(&reopened, &format!("{name} {format:?}"));
            }
        }
    }

    /// A footnote in a cell of the table (Hangul 2024, 12-15): with 쪽 영역 안으로 제한 on, the
    /// note stands at the foot of page 1, the anchor line's page, which so ends at "after 33",
    /// and the table moves whole to page 2. With it off, the note stands at the foot of the page
    /// the table stays on (over the table), and "end" opens page 2 as without a note.
    #[test]
    fn unsplit_table_taller_than_the_body_with_a_cell_footnote_lays_out_like_hangul() {
        let fixtures: [(&str, &[u8], [(Option<&str>, Option<&str>); 3], usize); 2] = [
            ("flow on", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-90rows-footnote.hwpx"),
                [(Some("before 1"), Some("after 33")), (None, None), (Some("after 34"), Some("after 60"))], 1),
            ("flow off", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-flow0-footnote.hwpx"),
                [(Some("before 1"), Some("before 5")), (Some("end"), Some("after 40")), (Some("after 41"), Some("after 60"))], 0),
        ];
        for (name, bytes, spans, table_page) in fixtures {
            let check = |document: &Document, label: &str| {
                let (_, body_bottom) = body_edges(document);
                let layout = document.layout(PageRange(0..document.inner.core.page_count())).unwrap();
                let summary: Vec<String> = layout.pages.iter().map(|page| format!("tables {:?} {:?}", page.tables, line_span(&words(page)))).collect();
                assert_eq!(layout.pages.len(), 3, "{label}: {summary:#?}");
                for (index, page) in layout.pages.iter().enumerate() {
                    let words = words(page);
                    assert_eq!(line_span(&words), spans[index], "{label} page {index}: {summary:#?}");
                    assert_eq!(page.tables.len(), usize::from(index == table_page), "{label} page {index}: {summary:#?}");
                    let note = words.iter().find(|word| word.0 == "note");
                    assert_eq!(note.is_some(), index == 0, "{label} page {index}: {words:?}");
                    if let Some(note) = note {
                        assert!(note.2 > body_bottom - 2.0 * 1600.0 / 75.0 && note.2 < body_bottom, "{label}: {note:?}");
                    }
                }
                let table = layout.pages[table_page].tables[0];
                assert!((table.height - 90.0 * 1282.0 / 75.0).abs() < 0.5 && table.y + table.height > body_bottom, "{label}: {table:?}");
            };
            let document = open_document(bytes).unwrap();
            check(&document, name);
            for (format, reopened) in reopened(&document) {
                check(&reopened, &format!("{name} {format:?}"));
            }
        }
    }

    /// 쪽 영역 안으로 제한 off with text after the table, text on both sides, and captions above
    /// and at the left (Hangul 2024, 12-15): the table stands whole at its anchor (below a top
    /// caption by the caption's line and gap), and the anchor's text opens page 2 as one line
    /// above "end"; an empty anchor leaves no line there. Hangul's saved files keep line positions
    /// that do not count the anchor's text line (they save "after 41" at a page top), but Hangul
    /// shows and reopens them with page 2 ending at "after 39"; the HWP file too.
    #[test]
    fn unsplit_flow_off_table_taller_than_the_body_with_text_after_it_or_a_caption_stays_like_hangul() {
        let text = |first: &'static str| -> [(Option<(&'static str, &'static str)>, bool); 3] {
            [(Some(("before 1", "before 5")), true), (Some((first, "after 39")), false), (Some(("after 40", "after 60")), false)]
        };
        let empty = [(Some(("before 1", "before 5")), true), (Some(("end", "after 40")), false), (Some(("after 41", "after 60")), false)];
        let fixtures: [(&str, &[u8], [(Option<(&str, &str)>, bool); 3]); 4] = [
            ("trail", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-flow0-trail.hwpx"), text("trail")),
            ("trail hwp", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-flow0-trail.hwp"), text("trail")),
            ("lead trail", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-flow0-lead-trail.hwpx"), text("leadtrail")),
            ("caption left", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-flow0-caption-left.hwpx"), empty),
        ];
        for (name, bytes, pages) in fixtures {
            let document = open_document(bytes).unwrap();
            assert_hangul_flow_off_long_table(&document, &format!("Hangul {name}"), 90, &pages, true);
            for (format, reopened) in reopened(&document) {
                assert_hangul_flow_off_long_table(&reopened, &format!("Hangul {name} {format:?}"), 90, &pages, true);
            }
        }
        let top = open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-flow0-caption-top.hwpx")).unwrap();
        let check = |document: &Document, label: &str| {
            let (_, body_bottom) = body_edges(document);
            let layout = document.layout(PageRange(0..document.inner.core.page_count())).unwrap();
            let summary: Vec<String> = layout.pages.iter().map(|page| format!("tables {:?} {:?}", page.tables, line_span(&words(page)))).collect();
            assert_eq!(layout.pages.len(), 3, "{label}: {summary:#?}");
            let first = words(&layout.pages[0]);
            assert_eq!(line_span(&first), (Some("before 1"), Some("before 5")), "{label}: {summary:#?}");
            assert_eq!(line_span(&words(&layout.pages[1])), (Some("end"), Some("after 40")), "{label}: {summary:#?}");
            assert_eq!(line_span(&words(&layout.pages[2])), (Some("after 41"), Some("after 60")), "{label}: {summary:#?}");
            let [table] = layout.pages[0].tables.as_slice() else { panic!("{label}: {summary:#?}") };
            let above = first.iter().find(|word| word.0 == "before 5").unwrap().2 + 1600.0 / 75.0 + 283.0 / 75.0;
            let caption = first.iter().find(|word| word.0.contains("cap")).unwrap_or_else(|| panic!("{label}: {first:?}"));
            assert!((caption.2 - above).abs() < 1.0, "{label}: {caption:?}");
            assert!((table.y - (above + 1850.0 / 75.0)).abs() < 0.5, "{label}: {table:?}");
            assert!(table.y + table.height > body_bottom && layout.pages[1].tables.is_empty(), "{label}: {summary:#?}");
        };
        check(&top, "Hangul caption top");
        for (format, reopened) in reopened(&top) {
            check(&reopened, &format!("Hangul caption top {format:?}"));
        }
    }

    /// What one text column of a page holds in `assert_hangul_multicolumn_unsplit`: its first and
    /// last body line (or none) and whether the table stands in it.
    type ColumnFrame = (Option<(&'static str, &'static str)>, bool);

    /// Checks an unsplit table in a document of `count` equal columns (gap 2268 HWPUNITs, A4)
    /// against Hangul 2024 (12-15 and 12-16, private COM instances, `GetPageText` and
    /// `CreatePageImage` at 96 DPI). `pages` gives every column of every page. A table in a column
    /// with no line before it stands at the column top below its 283 HWPUNIT top outer margin; a
    /// table after lines stands below the last of them (flow off, at its anchor) and, if it is
    /// taller than the rest, runs past the body. Lines after a table in the same column follow it
    /// below its bottom outer margin. No line's text runs past the body.
    fn assert_hangul_multicolumn_unsplit(document: &Document, label: &str, count: usize, rows: u16, row_height: f64, pages: &[&[ColumnFrame]]) {
        let section = &document.inner.core.document().sections[0];
        let body = ::rhwp::model::page::PageAreas::from_page_def(&section.section_def.page_def).body_area;
        let (left, width) = (f64::from(body.left) / 75.0, f64::from(body.right - body.left) / 75.0);
        let (body_top, body_bottom) = body_edges(document);
        let gap = 2268.0 / 75.0;
        let pitch = (width + gap) / count as f64;
        let column_of = |x: f64| ((((x + 1.0) - left) / pitch).floor().max(0.0) as usize).min(count - 1);
        let line = 1600.0 / 75.0;
        let margin = 283.0 / 75.0;
        let layout = document.layout(PageRange(0..document.inner.core.page_count())).unwrap();
        let summary: Vec<String> = layout.pages.iter().map(|page| {
            let words = words(page);
            let columns: Vec<_> = (0..count).map(|column| {
                let lines: Vec<&(String, f64, f64)> = words.iter().filter(|word| column_of(word.1) == column).collect();
                (lines.first().map(|word| (word.0.clone(), word.2)), lines.last().map(|word| (word.0.clone(), word.2)))
            }).collect();
            format!("tables {:?} columns {columns:?}", page.tables)
        }).collect();
        assert_eq!(layout.pages.len(), pages.len(), "{label}: {summary:#?}");
        for (index, (page, expected)) in layout.pages.iter().zip(pages).enumerate() {
            assert_eq!(expected.len(), count, "{label}");
            let words = words(page);
            for (column, (span, has_table)) in expected.iter().enumerate() {
                let lines: Vec<&(String, f64, f64)> = words.iter().filter(|word| column_of(word.1) == column)
                    .filter(|word| ["before", "lead", "trail", "end", "after"].iter().any(|text| word.0.starts_with(text))).collect();
                assert_eq!((lines.first().map(|word| word.0.as_str()), lines.last().map(|word| word.0.as_str())),
                    span.map_or((None, None), |(first, last)| (Some(first), Some(last))),
                    "{label} page {index} column {column}: {summary:#?}");
                for word in &lines {
                    // A line's text (1000) ends inside the body; its spacing (600) may run past it.
                    assert!(word.2 + 1000.0 / 75.0 <= body_bottom + 0.5, "{label} page {index} column {column}: {word:?}");
                }
                let tables: Vec<&crate::Rect> = page.tables.iter().filter(|table| column_of(table.x) == column).collect();
                assert_eq!(tables.len(), usize::from(*has_table), "{label} page {index} column {column}: {summary:#?}");
                let Some(table) = tables.first() else { continue };
                assert!((table.height - f64::from(rows) * row_height).abs() < 0.5, "{label} page {index}: {table:?}");
                assert!((table.x - (left + column as f64 * pitch)).abs() < 5.0, "{label} page {index}: {table:?}");
                let before: Vec<&&(String, f64, f64)> = lines.iter().filter(|word| word.2 < table.y).collect();
                let top = before.last().map_or(body_top, |word| word.2 + line) + margin;
                assert!((table.y - top).abs() < 0.5, "{label} page {index} column {column}: {table:?} {summary:#?}");
                if let Some(after) = lines.iter().find(|word| word.2 > table.y) {
                    assert!((after.2 - (table.y + table.height + margin)).abs() < 0.5, "{label} page {index} column {column}: {after:?} {table:?}");
                }
            }
        }
    }

    /// `document` and its HWP and HWPX copies.
    fn with_reopened(document: Document, label: &str) -> Vec<(String, Document)> {
        let copies = reopened(&document);
        let mut all = vec![(label.to_owned(), document)];
        all.extend(copies.into_iter().map(|(format, copy)| (format!("{label} {format:?}"), copy)));
        all
    }

    /// `unsplit_long_table` or `flow_off_long_table` in `count` columns with Hangul's 2268 gap
    /// (through the engine: 단 설정 takes plain body sections only).
    fn in_columns(mut document: Document, count: u8) -> Document {
        document.inner.core.set_column_def_native(0, u16::from(count), 0, true, 2268).unwrap();
        assert_eq!(document.section_columns(0).unwrap(), (count, crate::PageLength(2268)));
        document
    }

    /// An unsplit table taller than a column in two or three columns (Hangul 2024, 12-15 and
    /// 12-16): with 쪽 영역 안으로 제한 on the table moves whole to the top of the next column — on
    /// the same page, or the first column of the next page when its anchor is in the last column —
    /// and runs past the body there. The empty anchor line and the text after it keep filling the
    /// anchor's column, skip the table's column and go on in the column after it. With few lines
    /// after the table the table still takes the next column.
    #[test]
    fn unsplit_table_taller_than_a_column_moves_to_the_next_column_like_hangul() {
        let row = 1282.0 / 75.0;
        let two: &[&[ColumnFrame]] = &[
            &[(Some(("before 1", "after 34")), false), (None, true)],
            &[(Some(("after 35", "after 60")), false), (None, false)],
        ];
        let three: &[&[ColumnFrame]] = &[&[(Some(("before 1", "after 34")), false), (None, true), (Some(("after 35", "after 60")), false)]];
        let cases: Vec<(&str, Document, usize, &[&[ColumnFrame]])> = vec![
            ("2 columns", open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-2col.hwpx")).unwrap(), 2, two),
            ("2 columns hwp", open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-2col.hwp")).unwrap(), 2, two),
            ("2 columns short", open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-2col-short.hwpx")).unwrap(), 2,
                &[&[(Some(("before 1", "after 5")), false), (None, true)]]),
            ("2 columns last", open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-2col-last.hwpx")).unwrap(), 2,
                &[&[(Some(("before 1", "before 41")), false), (Some(("before 42", "after 34")), false)],
                  &[(None, true), (Some(("after 35", "after 60")), false)]]),
            ("3 columns", open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-3col.hwpx")).unwrap(), 3, three),
            ("3 columns mid", open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-3col-mid.hwpx")).unwrap(), 3,
                &[&[(Some(("before 1", "before 41")), false), (Some(("before 42", "after 34")), false), (None, true)],
                  &[(Some(("after 35", "after 60")), false), (None, false), (None, false)]]),
            ("own 2 columns", in_columns(unsplit_long_table(90, 60), 2), 2, two),
            ("own 3 columns", in_columns(unsplit_long_table(90, 60), 3), 3, three),
        ];
        for (name, document, count, pages) in cases {
            for (label, document) in with_reopened(document, name) {
                assert_hangul_multicolumn_unsplit(&document, &label, count, 90, row, pages);
            }
        }
    }

    /// The same tables with 쪽 영역 안으로 제한 off (Hangul 2024, 12-15 and 12-16): the table stands
    /// whole at its anchor below the lines before it and runs past the body; "end" starts at the
    /// top of the next column (the first column of the next page after the last column).
    #[test]
    fn unsplit_flow_off_table_taller_than_a_column_stays_at_its_anchor_in_columns_like_hangul() {
        let row = 1282.0 / 75.0;
        let two: &[&[ColumnFrame]] = &[
            &[(Some(("before 1", "before 5")), true), (Some(("end", "after 40")), false)],
            &[(Some(("after 41", "after 60")), false), (None, false)],
        ];
        let three: &[&[ColumnFrame]] = &[&[(Some(("before 1", "before 5")), true), (Some(("end", "after 40")), false), (Some(("after 41", "after 60")), false)]];
        let cases: Vec<(&str, Document, usize, &[&[ColumnFrame]])> = vec![
            ("2 columns", open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-flow0-2col.hwpx")).unwrap(), 2, two),
            ("2 columns hwp", open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-flow0-2col.hwp")).unwrap(), 2, two),
            ("2 columns last", open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-flow0-2col-last.hwpx")).unwrap(), 2,
                &[&[(Some(("before 1", "before 41")), false), (Some(("before 42", "before 46")), true)],
                  &[(Some(("end", "after 40")), false), (Some(("after 41", "after 60")), false)]]),
            ("3 columns", open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-flow0-3col.hwpx")).unwrap(), 3, three),
            ("own 2 columns", in_columns(flow_off_long_table(90, 60), 2), 2, two),
            ("own 3 columns", in_columns(flow_off_long_table(90, 60), 3), 3, three),
        ];
        for (name, document, count, pages) in cases {
            for (label, document) in with_reopened(document, name) {
                assert_hangul_multicolumn_unsplit(&document, &label, count, 90, row, pages);
            }
        }
    }

    /// An unsplit 30-row table that fits in a column but not in the rest of the anchor's column
    /// (Hangul 2024, 12-16, two columns, 30 lines before it): with 쪽 영역 안으로 제한 on it moves to
    /// the top of the next column (of the next page from the last column); the empty anchor line,
    /// "end" and "after 1".."after 9" fill the anchor's column and "after 10" follows below the
    /// table. With it off the table stands at its anchor below "before 30", runs past the body,
    /// and "end" starts the next column.
    #[test]
    fn unsplit_table_missing_the_rest_of_a_column_moves_to_the_next_column_like_hangul() {
        let row = 1282.0 / 75.0;
        let flow_on: &[&[ColumnFrame]] = &[
            &[(Some(("before 1", "after 9")), false), (Some(("after 10", "after 26")), true)],
            &[(Some(("after 27", "after 60")), false), (None, false)],
        ];
        let cases: Vec<(&str, Document, &[&[ColumnFrame]])> = vec![
            ("flow on", open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/table-unsplit-30rows-2col.hwpx")).unwrap(), flow_on),
            ("flow on hwp", open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/table-unsplit-30rows-2col.hwp")).unwrap(), flow_on),
            ("flow on last", open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/table-unsplit-30rows-2col-last.hwpx")).unwrap(),
                &[&[(Some(("before 1", "before 41")), false), (Some(("before 42", "after 9")), false)],
                  &[(Some(("after 10", "after 26")), true), (Some(("after 27", "after 60")), false)]]),
            ("flow off", open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/table-unsplit-30rows-flow0-2col.hwpx")).unwrap(),
                &[&[(Some(("before 1", "before 30")), true), (Some(("end", "after 40")), false)],
                  &[(Some(("after 41", "after 60")), false), (None, false)]]),
        ];
        for (name, document, pages) in cases {
            for (label, document) in with_reopened(document, name) {
                assert_hangul_multicolumn_unsplit(&document, &label, 2, 30, row, pages);
            }
        }
    }

    /// Each page's first and last body line and its tables, for the 12-17 checks below; panics
    /// unless the pages are `spans` and the tables per page are `tables`.
    fn assert_page_spans(document: &Document, label: &str, spans: &[(Option<&str>, Option<&str>)], tables: &[usize]) -> Vec<crate::Page> {
        let layout = document.layout(PageRange(0..document.inner.core.page_count())).unwrap();
        let summary: Vec<String> = layout.pages.iter().map(|page| format!("tables {:?} {:?}", page.tables, line_span(&words(page)))).collect();
        assert_eq!(layout.pages.len(), spans.len(), "{label}: {summary:#?}");
        for (index, page) in layout.pages.iter().enumerate() {
            assert_eq!(line_span(&words(page)), spans[index], "{label} page {index}: {summary:#?}");
            assert_eq!(page.tables.len(), tables[index], "{label} page {index}: {summary:#?}");
        }
        layout.pages
    }

    /// The boxes of the body pictures the engine draws on page `index` (render tree image nodes).
    fn picture_boxes(document: &Document, index: u32) -> Vec<crate::Rect> {
        fn walk(node: &::rhwp::renderer::render_tree::RenderNode, boxes: &mut Vec<crate::Rect>) {
            if let ::rhwp::renderer::render_tree::RenderNodeType::Image(image) = &node.node_type {
                if node.visible && image.para_index.is_some() && image.cell_index.is_none() {
                    boxes.push(super::super::page_rect(node.bbox));
                }
            }
            for child in &node.children {
                walk(child, boxes);
            }
        }
        let tree = document.inner.core.build_page_render_tree(index).unwrap();
        let mut boxes = Vec::new();
        walk(&tree.root, &mut boxes);
        boxes
    }

    /// The top of `text` among the words of `page`.
    fn word_y(page: &crate::Page, text: &str, label: &str) -> f64 {
        words(page).iter().find(|word| word.0 == text).unwrap_or_else(|| panic!("{label}: no {text} in {:?}", words(page))).2
    }

    /// A small table in the anchor paragraph of a 90-row unsplit table, after or before it
    /// (Hangul 2024, 12-15, one column): with 쪽 영역 안으로 제한 on the small table stays at the
    /// anchor below "before 5" and its 283 top outer margin, the empty anchor line follows below
    /// it and its bottom outer margin, "end" one line lower, and only the big table moves to page
    /// 2, so page 1 ends at "after 33". With it off both tables stand at the anchor, their tops
    /// together, and the empty anchor line opens page 2 above "end" (page 2 ends at "after 39").
    #[test]
    fn unsplit_table_with_a_small_table_in_its_anchor_lays_out_like_hangul() {
        let (line, margin, big) = (1600.0 / 75.0, 283.0 / 75.0, 90.0 * 1282.0 / 75.0);
        let flow_on: [(&str, &[u8]); 2] = [
            ("after", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-90rows-small.hwpx")),
            ("before", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-90rows-small-before.hwpx")),
        ];
        for (name, bytes) in flow_on {
            // Hangul's "after" file keeps line positions of an older layout that did not count the
            // small table (12-17); the engine reads them back as Hangul shows the file, so the HWP
            // and HWPX copies and an edit below the tables keep Hangul's pages and positions.
            let mut edited = open_document(bytes).unwrap();
            edited.apply(crate::DocumentEdit::ReplaceText {
                range: crate::TextRange { paragraph: crate::BodyParagraph { section: 0, paragraph: 8 }, bytes: 0..0 },
                replacement: "x",
            }).unwrap();
            let mut documents = with_reopened(open_document(bytes).unwrap(), name);
            documents.push((format!("{name} edited"), edited));
            for (label, document) in documents {
                let (body_top, _) = body_edges(&document);
                let pages = assert_page_spans(&document, &label,
                    &[(Some("before 1"), Some("after 33")), (None, None), (Some("after 34"), Some("after 60"))], &[1, 1, 0]);
                let small = pages[0].tables[0];
                assert!((small.y - (word_y(&pages[0], "before 5", &label) + line + margin)).abs() < 0.5, "{label}: {small:?}");
                assert!(small.height < 2.0 * line, "{label}: {small:?}");
                assert!((word_y(&pages[0], "end", &label) - (small.y + small.height + margin + line)).abs() < 0.5, "{label}: {small:?}");
                assert!((word_y(&pages[0], "after 33", &label) - (word_y(&pages[0], "end", &label) + 33.0 * line)).abs() < 0.5, "{label}");
                let table = pages[1].tables[0];
                assert!((table.y - (body_top + margin)).abs() < 0.5 && (table.height - big).abs() < 0.5, "{label}: {table:?}");
            }
        }
        let flow_off = open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-flow0-small.hwpx")).unwrap();
        for (label, document) in with_reopened(flow_off, "flow off") {
            let (body_top, _) = body_edges(&document);
            let pages = assert_page_spans(&document, &label,
                &[(Some("before 1"), Some("before 5")), (Some("end"), Some("after 39")), (Some("after 40"), Some("after 60"))], &[2, 0, 0]);
            let top = word_y(&pages[0], "before 5", &label) + line + margin;
            for table in &pages[0].tables {
                assert!((table.y - top).abs() < 0.5, "{label}: {:?}", pages[0].tables);
            }
            assert!((word_y(&pages[1], "end", &label) - (body_top + line)).abs() < 0.5, "{label}");
        }
    }

    /// A picture placed 위아래 (not as a character) in the anchor paragraph of a 90-row unsplit
    /// table (Hangul 2024, 12-17, one column, a 18000×9000 picture after the table, 쪽 영역 안으로
    /// 제한 on): the picture stands at the anchor below "before 5", the empty anchor line and "end"
    /// follow below it, page 1 ends at "after 28", and only the table moves to page 2.
    #[test]
    fn unsplit_table_with_a_picture_in_its_anchor_lays_out_like_hangul() {
        let (line, margin, picture_height) = (1600.0 / 75.0, 283.0 / 75.0, 9000.0 / 75.0);
        let document = open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-90rows-float-picture.hwpx")).unwrap();
        for (label, document) in with_reopened(document, "float picture") {
            let (body_top, _) = body_edges(&document);
            let pages = assert_page_spans(&document, &label,
                &[(Some("before 1"), Some("after 28")), (None, None), (Some("after 29"), Some("after 60"))], &[0, 1, 0]);
            let boxes: Vec<Vec<crate::Rect>> = (0..pages.len() as u32).map(|index| picture_boxes(&document, index)).collect();
            assert_eq!(boxes.iter().map(Vec::len).collect::<Vec<_>>(), [1, 0, 0], "{label}: {boxes:?}");
            let picture = boxes[0][0];
            assert!((picture.height - picture_height).abs() < 0.5, "{label}: {picture:?}");
            assert!((picture.y - (word_y(&pages[0], "before 5", &label) + line)).abs() < 1.0, "{label}: {picture:?}");
            let end = word_y(&pages[0], "end", &label) - (picture.y + picture.height);
            assert!((end - line).abs() < 0.5, "{label}: end {end} below the picture");
            let table = pages[1].tables[0];
            assert!((table.y - (body_top + margin)).abs() < 0.5, "{label}: {table:?}");
        }
    }

    /// The same picture as a character (글자처럼 취급) in the anchor of the 90-row unsplit table
    /// (Hangul 2024, 12-17, the file above with the picture set as a character, and the table's
    /// 쪽 영역 안으로 제한 off as well): it goes with the anchor line like anchor text. With the
    /// limit on, the picture line stays at the anchor below "before 5", "end" follows it, page 1
    /// ends at "after 29" and only the table moves to page 2. With it off the table stands at the
    /// anchor on page 1 and the picture line opens page 2, which ends at "after 34".
    #[test]
    fn unsplit_table_with_a_character_picture_in_its_anchor_lays_out_like_hangul() {
        let (line, margin, picture_height) = (1600.0 / 75.0, 283.0 / 75.0, 9000.0 / 75.0);
        let document = open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-90rows-tac-picture.hwpx")).unwrap();
        for (label, document) in with_reopened(document, "character picture") {
            let (body_top, _) = body_edges(&document);
            let pages = assert_page_spans(&document, &label,
                &[(Some("before 1"), Some("after 29")), (None, None), (Some("after 30"), Some("after 60"))], &[0, 1, 0]);
            let boxes: Vec<Vec<crate::Rect>> = (0..pages.len() as u32).map(|index| picture_boxes(&document, index)).collect();
            assert_eq!(boxes.iter().map(Vec::len).collect::<Vec<_>>(), [1, 0, 0], "{label}: {boxes:?}");
            let picture = boxes[0][0];
            assert!((picture.height - picture_height).abs() < 0.5, "{label}: {picture:?}");
            assert!((picture.y - (word_y(&pages[0], "before 5", &label) + line)).abs() < 1.5, "{label}: {picture:?}");
            let end = word_y(&pages[0], "end", &label) - (picture.y + picture.height);
            assert!(end > 0.0 && end < line, "{label}: end {end} below the picture");
            let table = pages[1].tables[0];
            assert!((table.y - (body_top + margin)).abs() < 0.5, "{label}: {table:?}");
        }
        let fixtures: [(&str, &[u8]); 2] = [
            ("flow off", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-flow0-tac-picture.hwpx")),
            ("flow off hwp", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-flow0-tac-picture.hwp")),
        ];
        for (name, bytes) in fixtures {
            for (label, document) in with_reopened(open_document(bytes).unwrap(), name) {
                let (body_top, _) = body_edges(&document);
                let pages = assert_page_spans(&document, &label,
                    &[(Some("before 1"), Some("before 5")), (Some("end"), Some("after 34")), (Some("after 35"), Some("after 60"))], &[1, 0, 0]);
                let boxes: Vec<Vec<crate::Rect>> = (0..pages.len() as u32).map(|index| picture_boxes(&document, index)).collect();
                assert_eq!(boxes.iter().map(Vec::len).collect::<Vec<_>>(), [0, 1, 0], "{label}: {boxes:?}");
                let picture = boxes[1][0];
                assert!((picture.y - body_top).abs() < 1.5, "{label}: {picture:?}");
                let end = word_y(&pages[1], "end", &label) - (picture.y + picture.height);
                assert!(end > 0.0 && end < line, "{label}: end {end} below the picture");
                let table = pages[0].tables[0];
                assert!((table.y - (word_y(&pages[0], "before 5", &label) + line + margin)).abs() < 1.0, "{label}: {table:?}");
            }
        }
    }

    /// Text and a cell footnote together in the anchor of a 90-row unsplit table with 쪽 영역
    /// 안으로 제한 off (Hangul 2024, 12-17, "lead" before the table): the table stays at its anchor
    /// on page 1, and the footnote follows the "lead" line to the foot of page 2, which so ends at
    /// "after 38" (one line earlier than without the note).
    #[test]
    fn unsplit_flow_off_table_with_text_and_a_cell_footnote_lays_out_like_hangul() {
        let document = open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-flow0-lead-footnote.hwpx")).unwrap();
        for (label, document) in with_reopened(document, "lead footnote") {
            let (body_top, body_bottom) = body_edges(&document);
            let pages = assert_page_spans(&document, &label,
                &[(Some("before 1"), Some("before 5")), (Some("lead"), Some("after 38")), (Some("after 39"), Some("after 60"))], &[1, 0, 0]);
            assert!((word_y(&pages[1], "lead", &label) - body_top).abs() < 0.5, "{label}");
            for (index, page) in pages.iter().enumerate() {
                let note = words(page).into_iter().find(|word| word.0 == "note");
                assert_eq!(note.is_some(), index == 1, "{label} page {index}: {:?}", words(page));
                if let Some(note) = note {
                    assert!(note.2 > body_bottom - 2.0 * 1600.0 / 75.0 && note.2 < body_bottom, "{label}: {note:?}");
                }
            }
        }
    }

    /// Two 90-row unsplit tables, the second anchored on an empty paragraph after "after 2"
    /// (Hangul 2024, 12-17). With 쪽 영역 안으로 제한 on each takes a page of its own in turn (pages
    /// 2 and 3, the HWP file too) while both empty anchor lines and the text after them fill page
    /// 1 to "after 33"; "after 34" opens page 4. With it off each stands at its anchor: "end",
    /// "after 1" and "after 2" open page 2 above the second table and "after 3" opens page 3.
    /// Hangul's saved files keep line positions of an older layout after the tables (a page top
    /// at "after 9"); Hangul shows them as made, and so does the engine.
    #[test]
    fn two_unsplit_tables_taller_than_the_body_lay_out_like_hangul() {
        let (line, margin, big) = (1600.0 / 75.0, 283.0 / 75.0, 90.0 * 1282.0 / 75.0);
        let fixtures: [(&str, &[u8]); 2] = [
            ("twin", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-twin.hwpx")),
            ("twin hwp", include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-twin.hwp")),
        ];
        for (name, bytes) in fixtures {
            for (label, document) in with_reopened(open_document(bytes).unwrap(), name) {
                let (body_top, _) = body_edges(&document);
                let pages = assert_page_spans(&document, &label,
                    &[(Some("before 1"), Some("after 33")), (None, None), (None, None), (Some("after 34"), Some("after 60"))], &[0, 1, 1, 0]);
                assert!((word_y(&pages[0], "after 3", &label) - word_y(&pages[0], "after 2", &label) - 2.0 * line).abs() < 0.5, "{label}");
                for (index, first) in [(1, "r1"), (2, "s1")] {
                    let table = pages[index].tables[0];
                    assert!((table.y - (body_top + margin)).abs() < 0.5 && (table.height - big).abs() < 0.5, "{label} page {index}: {table:?}");
                    assert!(pages[index].text.iter().any(|run| run.text.trim() == first), "{label} page {index}");
                }
            }
        }
        let flow_off = open_document(include_bytes!("../../../../apps/editor-native/tests/fixtures/long-table-unsplit-flow0-twin.hwpx")).unwrap();
        for (label, document) in with_reopened(flow_off, "flow off twin") {
            let pages = assert_page_spans(&document, &label,
                &[(Some("before 1"), Some("before 5")), (Some("end"), Some("after 2")), (Some("after 3"), Some("after 43")), (Some("after 44"), Some("after 60"))], &[1, 1, 0, 0]);
            let table = pages[1].tables[0];
            assert!((table.y - (word_y(&pages[1], "after 2", &label) + line + margin)).abs() < 0.5, "{label}: {table:?}");
        }
    }

    /// The body tables of `document`, in order.
    fn body_tables(document: &Document) -> Vec<TableAddress> {
        document.inner.core.document().sections[0].paragraphs.iter().enumerate().flat_map(|(paragraph, host)| {
            host.controls.iter().enumerate().filter(|(_, control)| matches!(control, Control::Table(_)))
                .map(move |(control, _)| TableAddress { anchor: BodyParagraph { section: 0, paragraph }, control })
        }).collect()
    }

    /// A table's placement as Hangul stores it: flow with text, relations, alignments, offsets,
    /// wrap, numbering kind and the HWP object attribute bits (without the caption bit).
    fn placement(document: &Document, address: TableAddress) -> (bool, HorzRelTo, VertRelTo, HorzAlign, VertAlign, u32, u32, TextWrap, String, u32) {
        let common = &body_table(&document.inner.core, address).unwrap().common;
        (common.flow_with_text, common.horz_rel_to, common.vert_rel_to, common.horz_align, common.vert_align,
            common.horizontal_offset, common.vertical_offset, common.text_wrap, format!("{:?}", common.numbering_type), common.attr & !(1 << 29))
    }

    /// The left edge of a table's first column as laid out on page 1.
    fn drawn_left(document: &Document, address: TableAddress) -> f64 {
        let layout = document.layout(PageRange(0..1)).unwrap();
        layout.pages[0].table_cells.iter().find(|cell| cell.table == address && cell.column == 0)
            .unwrap_or_else(|| panic!("{address:?} is not on page 1")).bounds.x
    }

    /// Hangul 2024 (표 만들기 through COM, 12-13) makes its body table from the column at the end
    /// of a plain paragraph and of paragraphs with a left margin, an indent, a right margin, a
    /// hanging indent and an empty paragraph with a left margin, and draws every one at the
    /// column's left edge plus the table's 283 outer margin (`hangul-margin-tables.*`; all six
    /// store `flowWithText="1" horzRelTo="COLUMN" numberingType="TABLE"`, HWP 0x082A2210).
    /// Jueony's new table at the end of each of those paragraphs, in Hangul's own document, is
    /// stored and drawn the same, live and after HWP and HWPX saves (it used to be placed from
    /// the paragraph and moved right by the margin out of the body, so Ctrl+N,T refused it).
    #[test]
    fn new_body_table_is_placed_from_the_column_like_hangul() {
        let fixtures: [(&str, &[u8]); 2] = [
            ("Hangul HWP", include_bytes!("../../tests/fixtures/hangul-margin-tables.hwp")),
            ("Hangul HWPX", include_bytes!("../../tests/fixtures/hangul-margin-tables.hwpx")),
        ];
        for (label, bytes) in fixtures {
            let mut document = open_document(bytes).unwrap();
            let hangul = body_tables(&document);
            assert_eq!(hangul.len(), 6, "{label}");
            let wanted = placement(&document, hangul[0]);
            assert_eq!(wanted, (true, HorzRelTo::Column, VertRelTo::Para, HorzAlign::Left, VertAlign::Top, 0, 0,
                TextWrap::TopAndBottom, "Table".to_owned(), 0x082A_2210), "{label}");
            let left = drawn_left(&document, hangul[0]);
            for &table in &hangul {
                assert_eq!(placement(&document, table), wanted, "{label} {table:?}");
                assert!((drawn_left(&document, table) - left).abs() < 0.02, "{label} {table:?}");
            }
            let body_left = f64::from(document.section_page_setup(0).unwrap().margins.left.0 + 283) / 75.0;
            assert!((left - body_left).abs() < 0.02, "{label}: {left} vs {body_left}");
            // From the last labelled paragraph back, so the earlier ones keep their places.
            let labels = ["plain", "left2000", "indent1000", "right3000", "hang"];
            let paragraphs: Vec<(usize, usize)> = document.inner.core.document().sections[0].paragraphs.iter().enumerate()
                .filter(|(_, paragraph)| labels.contains(&paragraph.text.as_str()))
                .map(|(index, paragraph)| (index, paragraph.text.len())).collect();
            assert_eq!(paragraphs.len(), labels.len(), "{label}");
            let margins: Vec<i32> = paragraphs.iter().map(|&(index, _)| {
                let shape = document.inner.core.document().sections[0].paragraphs[index].para_shape_id;
                document.inner.core.document().doc_info.para_shapes[usize::from(shape)].margin_left
            }).collect();
            assert!(margins.iter().any(|&margin| margin > 0), "{label}: {margins:?}");
            for &(index, byte) in paragraphs.iter().rev() {
                let at = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: index }, byte };
                document.insert_table_with_width(at, 2, 2, PageLength(41_954))
                    .unwrap_or_else(|error| panic!("{label} paragraph {index}: {error:?}"));
            }
            let all = body_tables(&document);
            assert_eq!(all.len(), 11, "{label}");
            let check = |document: &Document, context: &str| {
                for table in body_tables(document) {
                    assert_eq!(placement(document, table), wanted, "{context} {table:?}");
                    assert!((drawn_left(document, table) - left).abs() < 0.02, "{context} {table:?}");
                }
            };
            check(&document, label);
            for (format, saved) in FORMATS.into_iter().zip(encodings(&document)) {
                check(&open_document(&saved).unwrap(), &format!("{label} → {format:?}"));
            }
            let hwpx = document.encode(DocumentFormat::Hwpx).unwrap();
            let section = ::rhwp::parser::hwpx::reader::HwpxReader::open(&hwpx).unwrap().read_file("Contents/section0.xml").unwrap();
            assert_eq!(section.matches(r#"flowWithText="1" allowOverlap="0" holdAnchorAndSO="0" vertRelTo="PARA" horzRelTo="COLUMN" vertAlign="TOP" horzAlign="LEFT" vertOffset="0" horzOffset="0""#).count(), 11, "{label}");
            assert_eq!(section.matches(r#"numberingType="TABLE""#).count(), 11, "{label}");
        }
    }

    #[test]
    fn creation_layout_sets_row_heights_and_inline_placement_and_survives_saving() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let at = TextPosition { paragraph: FIRST, byte: 0 };
        let tiny = crate::TableCreationLayout { height: Some(PageLength(300)), treat_as_char: false, position: None, text_flow: None };
        assert_eq!(document.insert_table_with_layout(at, 3, 2, CUSTOM, tiny),
            Err(TableCreationError::Edit(EditDocumentError::InvalidTableSize)));
        let layout = crate::TableCreationLayout { height: Some(PageLength(3 * 2_000)), treat_as_char: true, position: None, text_flow: None };
        let receipt = document.insert_table_with_layout(at, 3, 2, CUSTOM, layout).unwrap();
        let check = |document: &Document, label: &str| {
            let tables = document.tables_in_paragraph(FIRST).unwrap();
            let table = body_table(&document.inner.core, tables[0]).unwrap();
            assert!(table.common.treat_as_char, "{label}");
            assert!(table.cells.iter().all(|cell| cell.height == 2_000), "{label}");
            assert_eq!(table.row_count, 3, "{label}");
        };
        check(&document, "edited");
        assert_eq!(receipt.rows, 3);
        for (format, bytes) in FORMATS.into_iter().zip(encodings(&document)) {
            check(&open_document(&bytes).unwrap(), &format!("{format:?}"));
        }
    }

    /// Hangul 2024's 표 만들기 (12-19, its dialog, 높이 임의 값 40.0 mm over 5 rows and 50.0 mm over
    /// 7 rows, saved as HWPX) stores the cells the height over the rows with the rows left over one
    /// unit taller from the bottom, the table as tall as typed (11338: 2267 ×2, 2268 ×3).
    #[test]
    fn creation_height_spreads_its_remainder_over_the_last_rows_like_hangul() {
        assert_eq!(super::chosen_row_heights(11_338, 5), [2_267, 2_267, 2_268, 2_268, 2_268]);
        assert_eq!(super::chosen_row_heights(14_173, 7), [2_024, 2_024, 2_025, 2_025, 2_025, 2_025, 2_025]);
        assert_eq!(super::chosen_row_heights(6_000, 3), [2_000; 3]);
        let mut document = new_document(NewDocument::default()).unwrap();
        let at = TextPosition { paragraph: FIRST, byte: 0 };
        let layout = crate::TableCreationLayout { height: Some(PageLength(11_338)), ..crate::TableCreationLayout::default() };
        document.insert_table_with_layout(at, 5, 2, PageLength(41_954), layout).unwrap();
        let check = |document: &Document, label: &str| {
            let tables = document.tables_in_paragraph(FIRST).unwrap();
            let table = body_table(&document.inner.core, tables[0]).unwrap();
            let heights: Vec<(u16, u32)> = table.cells.iter().map(|cell| (cell.row, cell.height)).collect();
            assert_eq!(heights, [(0, 2_267), (0, 2_267), (1, 2_267), (1, 2_267), (2, 2_268), (2, 2_268), (3, 2_268), (3, 2_268), (4, 2_268), (4, 2_268)], "{label}");
            assert_eq!(table.common.height, 11_338, "{label}");
        };
        check(&document, "edited");
        for (format, bytes) in FORMATS.into_iter().zip(encodings(&document)) {
            check(&open_document(&bytes).unwrap(), &format!("{format:?}"));
        }
    }

    /// 표 만들기 with 너비·높이·글자처럼 취급 in a section of columns (newspaper and parallel),
    /// which Hangul 2024 takes: the table is made in the column, as wide as asked up to the column,
    /// and a long table goes on over columns and pages.
    #[test]
    fn creation_layout_is_made_in_columns() {
        for kind in [0u8, 2] {
            let mut document = in_columns(new_document(NewDocument::default()).unwrap(), 2);
            if kind != 0 { assert_eq!(document.set_section_column_kind(0, kind), Ok(true)); }
            let column = document.table_column_width_at(FIRST).unwrap();
            assert_eq!(column, PageLength((42_520 - 2268) / 2), "kind {kind}");
            let at = TextPosition { paragraph: FIRST, byte: 0 };
            let wide = crate::TableCreationLayout { height: Some(PageLength(4_000)), ..crate::TableCreationLayout::default() };
            assert_eq!(document.insert_table_with_layout(at, 2, 2, PageLength(column.0), wide), Err(TableCreationError::InvalidWidth));
            let fitted = PageLength(column.0 - 566);
            let layout = crate::TableCreationLayout { height: Some(PageLength(3 * 2_000)), treat_as_char: true, position: None, text_flow: None };
            let receipt = document.insert_table_with_layout(at, 3, 2, fitted, layout)
                .unwrap_or_else(|error| panic!("kind {kind}: {error:?}"));
            assert_eq!(receipt.width, fitted);
            let check = |document: &Document, label: &str| {
                let table = body_table(&document.inner.core, receipt.table).unwrap();
                assert!(table.common.treat_as_char, "{label}");
                assert!(table.cells.iter().all(|cell| cell.height == 2_000), "{label}");
                assert_eq!(table.common.width, fitted.0, "{label}");
            };
            check(&document, &format!("kind {kind}"));
            for (format, bytes) in FORMATS.into_iter().zip(encodings(&document)) {
                check(&open_document(&bytes).unwrap(), &format!("kind {kind} {format:?}"));
            }

            // A long table with only 높이 goes on in the next column (newspaper) or the same column
            // of the next page (parallel), and every row is drawn.
            let mut long = in_columns(new_document(NewDocument::default()).unwrap(), 2);
            if kind != 0 { assert_eq!(long.set_section_column_kind(0, kind), Ok(true)); }
            let tall = crate::TableCreationLayout { height: Some(PageLength(60 * 1_500)), ..crate::TableCreationLayout::default() };
            let made = long.insert_table_with_layout(at, 60, 2, PageLength(12_000), tall)
                .unwrap_or_else(|error| panic!("kind {kind} long: {error:?}"));
            assert!(table_pages(&long.inner.core, made.table).unwrap() >= u32::from(kind == 2) + 1, "kind {kind}");
            let table = body_table(&long.inner.core, made.table).unwrap();
            assert!(table.cells.iter().all(|cell| cell.height == 1_500), "kind {kind} long");
            assert_eq!(table.page_break, ::rhwp::model::table::TablePageBreak::RowBreak, "kind {kind} long");
        }
    }

    #[test]
    fn creation_position_places_a_floating_table_and_survives_saving() {
        for position in [[0, 2, 0], [1, 0, 0], [2, 1, 2], [3, 2, 1]] {
            let mut document = new_document(NewDocument::default()).unwrap();
            let at = TextPosition { paragraph: FIRST, byte: 0 };
            let layout = crate::TableCreationLayout { height: None, treat_as_char: false, position: Some(position), text_flow: None };
            document.insert_table_with_layout(at, 2, 2, CUSTOM, layout).unwrap_or_else(|error| panic!("{position:?}: {error:?}"));
            let check = |document: &Document, label: &str| {
                let tables = document.tables_in_paragraph(FIRST).unwrap();
                let table = body_table(&document.inner.core, tables[0]).unwrap();
                assert!(placed_as(&table.common, position), "{position:?} {label}: {:?}", table.common);
            };
            check(&document, "edited");
            for (format, bytes) in FORMATS.into_iter().zip(encodings(&document)) {
                check(&open_document(&bytes).unwrap(), &format!("{format:?}"));
            }
        }
        assert!(placement_json([4, 0, 0]).is_none() && placement_json([0, 3, 0]).is_none() && placement_json([0, 0, 3]).is_none());
        // 글자처럼 취급 wins over a position.
        let mut document = new_document(NewDocument::default()).unwrap();
        let at = TextPosition { paragraph: FIRST, byte: 0 };
        let layout = crate::TableCreationLayout { height: None, treat_as_char: true, position: Some([2, 1, 2]), text_flow: None };
        let receipt = document.insert_table_with_layout(at, 2, 2, CUSTOM, layout).unwrap();
        assert!(body_table(&document.inner.core, receipt.table).unwrap().common.treat_as_char);
    }

    #[test]
    fn creation_text_flow_puts_text_on_one_side_and_survives_saving() {
        let sides = [TextFlow::BothSides, TextFlow::LeftOnly, TextFlow::RightOnly, TextFlow::LargestOnly];
        for (flow, side) in sides.into_iter().enumerate() {
            let mut document = new_document(NewDocument::default()).unwrap();
            let at = TextPosition { paragraph: FIRST, byte: 0 };
            let layout = crate::TableCreationLayout { height: None, treat_as_char: false, position: Some([0, 0, 0]), text_flow: Some(flow as u8) };
            document.insert_table_with_layout(at, 2, 2, CUSTOM, layout).unwrap();
            let check = |document: &Document, label: &str| {
                let tables = document.tables_in_paragraph(FIRST).unwrap();
                let table = body_table(&document.inner.core, tables[0]).unwrap();
                assert_eq!(table.common.text_flow, side, "{label}");
                assert!(placed_as(&table.common, [0, 0, 0]), "{label}");
            };
            check(&document, "edited");
            for (format, bytes) in FORMATS.into_iter().zip(encodings(&document)) {
                check(&open_document(&bytes).unwrap(), &format!("{format:?} {side:?}"));
            }
        }
        let mut document = new_document(NewDocument::default()).unwrap();
        let at = TextPosition { paragraph: FIRST, byte: 0 };
        let layout = crate::TableCreationLayout { height: None, treat_as_char: false, position: Some([0, 0, 0]), text_flow: Some(4) };
        assert!(document.insert_table_with_layout(at, 2, 2, CUSTOM, layout).is_err());
    }

    #[test]
    fn bordered_creation_reports_every_cell_edge_as_drawn() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let at = TextPosition { paragraph: FIRST, byte: 0 };
        let receipt = document.insert_table_with_width(at, 2, 3, CUSTOM).unwrap();
        let edges = document.table_cell_edges(receipt.table).unwrap();
        assert_eq!(edges.len(), 6);
        assert!(edges.iter().all(|(_, _, sides)| *sides == [true; 4]));
        let missing = crate::TableAddress { anchor: FIRST, control: receipt.table.control + 9 };
        assert!(document.table_cell_edges(missing).is_none());
        let marks = document.control_marks();
        assert!(marks.iter().any(|(_, name)| *name == "구역 나누기"), "{marks:?}");
        assert!(marks.iter().any(|(_, name)| *name == "표"), "{marks:?}");
    }

    #[test]
    fn sized_creation_makes_equal_columns_and_keeps_existing_content_in_both_formats() {
        let mut source = new_document(NewDocument::default()).unwrap();
        let core = &mut source.inner.core;
        core.insert_text_native(0, 0, 0, "앞🙂뒤😀").unwrap();
        core.apply_char_format_native(0, 0, 2, 4, r#"{"bold":true}"#).unwrap();
        core.insert_section_break_native(0, 0, 4).unwrap();
        core.create_table_native(1, 0, 0, 1, 2).unwrap();
        let at = TextPosition { paragraph: FIRST, byte: "앞🙂".len() };
        for format in FORMATS {
            let original = source.encode(format).unwrap();
            let mut styled = open_document(&original).unwrap();
            let mut standard = open_document(&original).unwrap();
            let other_address = styled.tables_in_paragraph(BodyParagraph { section: 1, paragraph: 0 }).unwrap()[0];
            let other = styled.layout(PageRange(1..2)).unwrap();
            let original_widths = body_table(&styled.inner.core, other_address).unwrap().get_column_widths();
            let receipt = styled.insert_table_with_width(at, 2, 2, CUSTOM).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            let address = receipt.table;
            assert_eq!(receipt.width, PageLength(CUSTOM.0 - 1), "equal columns, as Hangul makes them");
            assert_eq!((receipt.rows, receipt.columns), (2, 2));
            assert_eq!(address.anchor.paragraph, 1);
            assert_eq!(styled.paragraph_text(FIRST).unwrap(), "앞🙂");
            assert_widths(&styled, address, &[10_750, 10_750], 0);
            assert_widths(&styled, other_address, &original_widths, 1);
            assert_eq!(styled.layout(PageRange(1..2)).unwrap(), other);

            standard.apply(DocumentEdit::InsertTable { at, rows: 2, columns: 2 }).unwrap();
            assert_eq!(body_table(&standard.inner.core, address).unwrap().get_column_widths(), original_widths);
            assert!(body_table(&standard.inner.core, address).unwrap().common.width > CUSTOM.0);

            let mut reopened = open_document(&styled.encode(format).unwrap()).unwrap();
            assert_widths(&reopened, address, &[10_750, 10_750], 0);
            assert_widths(&reopened, other_address, &original_widths, 1);
            // The rest of the cut paragraph follows the table at once, as in Hangul 2024 (12-22).
            let following = BodyParagraph { section: 0, paragraph: 2 };
            assert_eq!(reopened.paragraph_text(following).unwrap(), "뒤😀");
            let layout = reopened.layout(PageRange(0..1)).unwrap();
            let bold = layout.pages[0].text.iter().filter(|run| run.font_weight == FontWeight::Bold)
                .map(|run| run.text.as_str()).collect::<String>();
            assert_eq!(bold, "뒤😀");
            let added = reopened.insert_table_column(address, 0, TableColumnSide::Right).unwrap();
            assert_eq!(added.inserted_column, 1);
            let output = open_document(&reopened.encode(format).unwrap()).unwrap();
            assert_widths(&output, address, &[10_750, 10_750, 10_750], 0);
            assert_widths(&output, other_address, &original_widths, 1);
        }
    }

    #[test]
    fn blank_document_anchor_remains_usable_in_both_formats() {
        let blank = new_document(NewDocument::default()).unwrap();
        for input in encodings(&blank) {
            let mut opened = open_document(&input).unwrap();
            let at = TextPosition { paragraph: FIRST, byte: 0 };
            let receipt = opened.insert_table_with_width(at, 1, 2, CUSTOM).unwrap();
            assert_eq!(receipt.table.anchor, FIRST);
            assert_widths(&opened, receipt.table, &[10_750, 10_750], 0);
            let cell = CellParagraph { table: receipt.table, row: 0, column: 1, paragraph: 0 };
            assert_eq!(opened.cell_paragraph_text(cell).unwrap(), "");
        }
    }

    #[test]
    fn available_width_uses_the_physical_paper_orientation() {
        let mut portrait = new_document(NewDocument::default()).unwrap();
        let at = TextPosition { paragraph: FIRST, byte: 0 };
        let width = PageLength(55_001);
        let before = encodings(&portrait);
        assert_eq!(portrait.insert_table_with_width(at, 1, 2, width), Err(TableCreationError::InvalidWidth));
        assert_eq!(encodings(&portrait), before);

        let mut landscape = portrait.section_page_setup(0).unwrap();
        landscape.orientation = PageOrientation::Landscape;
        portrait.set_section_page_setup(0, landscape).unwrap();
        for (format, input) in FORMATS.into_iter().zip(encodings(&portrait)) {
            let mut document = open_document(&input).unwrap();
            let result = document.insert_table_with_width(at, 1, 2, width).unwrap();
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.section_page_setup(0).unwrap(), landscape);
            assert_widths(&reopened, result.table, &[27_500, 27_500], 0);
        }
    }

    #[test]
    fn invalid_utf8_boundary_and_opaque_body_streams_are_rejected_before_editing() {
        let mut document = new_document(NewDocument::default()).unwrap();
        document.inner.core.insert_text_native(0, 0, 0, "가📝나").unwrap();
        let before = encodings(&document);
        let invalid = TextPosition { paragraph: FIRST, byte: "가".len() + 1 };
        assert_eq!(document.insert_table_with_width(invalid, 2, 2, CUSTOM),
            Err(TableCreationError::Edit(EditDocumentError::InvalidRange)));
        assert_eq!(encodings(&document), before);

        let mut imported = open_document(&before[0]).unwrap();
        let section = &mut imported.inner.core.document_mut().sections[0];
        section.raw_stream.as_mut().unwrap().extend_from_slice(&[0x44, 0x51, 0x5A]);
        section.seal_raw_provenance();
        let sealed = encodings(&imported);
        let valid = TextPosition { paragraph: FIRST, byte: "가📝".len() };
        assert_eq!(imported.insert_table_with_width(valid, 2, 2, CUSTOM),
            Err(TableCreationError::Edit(EditDocumentError::UnsupportedContent)));
        assert_eq!(encodings(&imported), sealed);
    }

    #[test]
    fn rejects_invalid_width_and_rolls_back_a_too_tall_table() {
        let mut source = new_document(NewDocument::default()).unwrap();
        let mut settings = source.section_page_setup(0).unwrap();
        // A body lower than one row: a table taller than a page is otherwise split over pages.
        settings.margins.bottom = PageLength(settings.paper_height.0 - settings.margins.top.0
            - settings.margins.header.0 - settings.margins.footer.0 - 1_000);
        source.set_section_page_setup(0, settings).unwrap();
        for input in encodings(&source) {
            let mut opened = open_document(&input).unwrap();
            let before = encodings(&opened);
            let layout = opened.layout(PageRange(0..1)).unwrap();
            let at = TextPosition { paragraph: FIRST, byte: 0 };
            for invalid in [PageLength(0), PageLength(2_040), PageLength(100_000)] {
                assert_eq!(opened.insert_table_with_width(at, 2, 2, invalid), Err(TableCreationError::InvalidWidth));
            }
            assert_eq!(opened.insert_table_with_width(at, 256, 17, CUSTOM),
                Err(TableCreationError::Edit(EditDocumentError::InvalidTableSize)));
            assert_eq!(opened.insert_table_with_width(at, 4, 2, CUSTOM), Err(TableCreationError::WouldChangeLayout));
            assert!(opened.tables_in_paragraph(FIRST).unwrap().is_empty());
            assert_eq!(opened.layout(PageRange(0..1)).unwrap(), layout);
            assert_eq!(encodings(&opened), before);
        }
    }
}

