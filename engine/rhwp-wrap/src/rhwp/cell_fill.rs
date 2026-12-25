use ::rhwp::model::{
    control::Control,
    raw_provenance::section_model_digest,
    style::{BorderFill, BorderLine, BorderLineType, Fill, FillType, GradientFill, SolidFill},
};
use ::rhwp::serializer::doc_info::serialize_border_fill;

use super::{DocumentCore, EngineDocument, body_table, resolve_cell_paragraph};
use super::cell_bold::cell_grid_bounds;
use super::preservation::{copy_section_model, doc_info_can_rebuild, document_resource_state,
    document_resource_state_with_doc_info, other_section_state, raw_section_can_rebuild};
use crate::{CellParagraph, DocumentFormat, EditDocumentError, TableAddress};

/// 표/셀 속성's 그러데이션: two colours, its 형태 (1 줄무늬, 2 원형, 3 원뿔, 4 사각형), 기울임 in
/// degrees, 가로·세로 중심 in percent, 번짐 정도 and 번짐 중심 (0–100).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TableGradient {
    pub start: [u8; 3],
    pub end: [u8; 3],
    pub kind: u8,
    pub angle: i16,
    pub center_x: i16,
    pub center_y: i16,
    pub blur: i16,
    pub blur_center: u8,
}

impl TableGradient {
    pub(super) fn valid(&self) -> bool {
        (1..=4).contains(&self.kind) && (0..360).contains(&self.angle) && (0..=100).contains(&self.center_x)
            && (0..=100).contains(&self.center_y) && (0..=255).contains(&self.blur) && self.blur_center <= 100
    }

    pub(super) fn model(&self) -> GradientFill {
        let colour = |[r, g, b]: [u8; 3]| u32::from_le_bytes([r, g, b, 0]);
        GradientFill {
            gradient_type: i16::from(self.kind),
            angle: self.angle,
            center_x: self.center_x,
            center_y: self.center_y,
            blur: self.blur,
            step_center: self.blur_center,
            colors: vec![colour(self.start), colour(self.end)],
            positions: Vec::new(),
        }
    }

    pub(super) fn from_model(model: &GradientFill) -> Option<Self> {
        let [start, end] = model.colors.as_slice() else { return None };
        let rgb = |colour: u32| { let [r, g, b, _] = colour.to_le_bytes(); [r, g, b] };
        let gradient = Self {
            start: rgb(*start),
            end: rgb(*end),
            kind: u8::try_from(model.gradient_type).ok()?,
            angle: model.angle,
            center_x: model.center_x,
            center_y: model.center_y,
            blur: model.blur,
            blur_center: model.step_center,
        };
        gradient.valid().then_some(gradient)
    }
}

impl EngineDocument {
    pub(crate) fn cell_fill(&self, target: CellParagraph) -> Result<Option<[u8; 3]>, EditDocumentError> {
        self.vertical_alignment_index(target)?;
        let table = body_table(&self.core, target.table).ok_or(EditDocumentError::UnsupportedContent)?;
        if !table.zones.is_empty() {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let id = resolve_cell_paragraph(&self.core, target)?.cell.border_fill_id;
        let border = id.checked_sub(1).and_then(|id| self.core.document().doc_info.border_fills.get(usize::from(id)))
            .ok_or(EditDocumentError::UnsupportedContent)?;
        if border.raw_data.as_ref().is_some_and(|raw| *raw != serialize_border_fill(border)) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        match (&border.fill.fill_type, border.fill.solid) {
            (FillType::None, None) if border.fill == Fill::default() => Ok(None),
            (FillType::Solid, Some(solid)) if plain_solid(&border.fill, solid) => {
                let [r, g, b, _] = solid.background_color.to_le_bytes();
                Ok(Some([r, g, b]))
            }
            _ => Err(EditDocumentError::UnsupportedContent),
        }
    }

    pub(crate) fn set_cell_fill(&mut self, target: CellParagraph, color: Option<[u8; 3]>) -> Result<bool, EditDocumentError> {
        if self.cell_fill(target)? == color {
            return Ok(false);
        }
        let cell = resolve_cell_paragraph(&self.core, target)?;
        let index = cell.index;
        let document = self.core.document();
        let mut info = document.doc_info.clone();
        let mut desired = info.border_fills[usize::from(cell.cell.border_fill_id - 1)].clone();
        let solid = color.map(|[r, g, b]| SolidFill {
            background_color: u32::from_le_bytes([r, g, b, 0]),
            pattern_color: desired.fill.solid.map_or(0, |fill| fill.pattern_color),
            pattern_type: -1,
        });
        desired.fill = Fill { fill_type: if solid.is_some() { FillType::Solid } else { FillType::None }, solid, ..Fill::default() };
        desired.raw_data = None;
        let existing = info.border_fills.iter().position(|border| {
            let mut border = border.clone();
            if border.raw_data.as_ref().is_some_and(|raw| *raw != serialize_border_fill(&border)) {
                return false;
            }
            border.raw_data = None;
            border == desired
        });
        let id = u16::try_from(existing.unwrap_or(info.border_fills.len()) + 1)
            .ok().filter(|&id| id < u16::MAX).ok_or(EditDocumentError::UnsupportedContent)?;
        let append = existing.is_none();
        if append {
            if !doc_info_can_rebuild(document) {
                return Err(EditDocumentError::UnsupportedContent);
            }
            info.border_fills.push(desired.clone());
        }
        let resources = document_resource_state_with_doc_info(document, &info);
        let anchor = target.table.anchor;
        let section = &document.sections[anchor.section];
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let Control::Table(table) = &mut expected.paragraphs[anchor.paragraph].controls[target.table.control] else {
            return Err(EditDocumentError::UnsupportedContent);
        };
        table.cells[index].border_fill_id = id;
        let neighbors = other_section_state(document, anchor.section);
        let bounds = cell_grid_bounds(&self.core, target.table)?;
        let payload = serde_json::json!({ "cells": [{ "cellIdx": index, "id": id }] }).to_string();
        self.atomic_edit(|core| {
            if append {
                core.document_mut().doc_info.border_fills.push(desired);
            }
            core.apply_cell_border_fill_ids_native(anchor.section, anchor.paragraph, target.table.control, &payload)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let document = core.document();
            if section_model_digest(&document.sections[anchor.section]) != section_model_digest(&expected)
                || other_section_state(document, anchor.section) != neighbors
                || document_resource_state(document) != resources
                || cell_grid_bounds(core, target.table)? != bounds
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        })?;
        Ok(true)
    }

    /// Makes a table a label sheet: every cell loses its borders (keeping its fill) and writes from
    /// the top. False when it already was one.
    pub(crate) fn make_label_table(&mut self, address: TableAddress, label: Option<[i32; 11]>) -> Result<bool, EditDocumentError> {
        // Hangul 2024's label cells have no lines, and those lines are white (12-24).
        let changed = self.rework_table_cells(address, true, &|_, _, desired| {
            for border in &mut desired.borders {
                *border = BorderLine { line_type: BorderLineType::None, width: 0, color: 0x00FF_FFFF };
            }
        })?;
        // Hangul 2024 keeps the label's measures with the table (HWPX `hp:label`; 12-25) and marks the
        // table with bit 28 of its attribute.
        let Some(label) = label else { return Ok(changed) };
        if body_table(&self.core, address).ok_or(EditDocumentError::UnsupportedContent)?.label == Some(label) {
            return Ok(changed);
        }
        let anchor = address.anchor;
        self.atomic_edit(|core| {
            let section = core.document_mut().sections.get_mut(anchor.section).ok_or(EditDocumentError::EditFailed)?;
            let Some(Control::Table(table)) = section.paragraphs.get_mut(anchor.paragraph)
                .and_then(|paragraph| paragraph.controls.get_mut(address.control))
            else {
                return Err(EditDocumentError::EditFailed);
            };
            table.label = Some(label);
            table.common.hwp5_gen_shape_attr_bit28 = true;
            section.raw_stream = None;
            Ok(true)
        })
    }

    /// Gives every cell of a table plain `line`s (thin, solid, in that colour) or none, and top
    /// alignment, keeping each cell's fill. False when nothing changed.
    pub(crate) fn restyle_table_cells(&mut self, address: TableAddress, line: Option<[u8; 3]>) -> Result<bool, EditDocumentError> {
        self.rework_table_cells(address, true, &|_, _, desired| set_lines(desired, line))
    }

    /// 표마당: thin `look[0]` lines (none when absent) around every cell, and fills by position —
    /// `look[1]` on the first row, `look[2]` down the first column, `look[3]` on every other row
    /// after that, and no fill elsewhere. False when the table already looks that way.
    pub(crate) fn set_table_look(&mut self, address: TableAddress, look: [Option<[u8; 3]>; 4]) -> Result<bool, EditDocumentError> {
        self.rework_table_cells(address, false, &|row, column, desired| {
            set_lines(desired, look[0]);
            let color = if row == 0 && look[1].is_some() {
                look[1]
            } else if column == 0 && look[2].is_some() {
                look[2]
            } else if row % 2 == 0 {
                look[3]
            } else {
                None
            };
            let solid = color.map(|[r, g, b]| SolidFill { background_color: u32::from_le_bytes([r, g, b, 0]), pattern_color: 0, pattern_type: -1 });
            desired.fill = Fill { fill_type: if solid.is_some() { FillType::Solid } else { FillType::None }, solid, ..Fill::default() };
        })
    }

    /// 표/셀 속성's 배경 for a whole table: the table itself takes one plain fill (none for `None`).
    /// False when it already had it.
    pub(crate) fn set_table_fill(&mut self, address: TableAddress, color: Option<[u8; 3]>) -> Result<bool, EditDocumentError> {
        self.set_table_fill_pattern(address, color, None)
    }

    /// 표/셀 속성's 배경 with 무늬: the table takes the face colour `color` and, over it, the
    /// pattern `(무늬 모양 1 가로줄 … 6 격자, 무늬 색)`. A pattern needs a face colour.
    pub(crate) fn set_table_fill_pattern(
        &mut self, address: TableAddress, color: Option<[u8; 3]>, pattern: Option<(u8, [u8; 3])>,
    ) -> Result<bool, EditDocumentError> {
        if pattern.is_some_and(|(kind, _)| !(1..=6).contains(&kind)) || (pattern.is_some() && color.is_none()) {
            return Err(EditDocumentError::InvalidRange);
        }
        // Without a pattern Hangul 2024 stores its grey (#999999) as the pattern colour (12-24).
        let (pattern_type, [pr, pg, pb]) = pattern.map_or((-1, [0x99, 0x99, 0x99]), |(kind, colour)| (i32::from(kind), colour));
        let solid = color.map(|[r, g, b]| SolidFill {
            background_color: u32::from_le_bytes([r, g, b, 0]),
            pattern_color: u32::from_le_bytes([pr, pg, pb, 0]),
            pattern_type,
        });
        self.set_table_own_fill(address, Fill { fill_type: if solid.is_some() { FillType::Solid } else { FillType::None }, solid, ..Fill::default() })
    }

    /// The fill of the table's own border fill; none when the table names no border fill.
    pub(super) fn table_own_fill(&self, address: TableAddress) -> Result<Fill, EditDocumentError> {
        let table = body_table(&self.core, address).ok_or(EditDocumentError::InvalidRange)?;
        Ok(table.border_fill_id.checked_sub(1)
            .and_then(|id| self.core.document().doc_info.border_fills.get(usize::from(id)))
            .map_or_else(Fill::default, |border| border.fill.clone()))
    }

    /// 표/셀 속성's 배경 goes on the table's own border fill, as Hangul 2024's dialog stores it
    /// (12-24): the cells keep their own fills and lines, and the table's shows behind them.
    /// False when the table already had it.
    pub(super) fn set_table_own_fill(&mut self, address: TableAddress, wanted: Fill) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        let table = body_table(&self.core, address).ok_or(InvalidRange)?;
        let current = table.border_fill_id.checked_sub(1)
            .and_then(|id| self.core.document().doc_info.border_fills.get(usize::from(id))).cloned();
        if current.as_ref().map_or_else(Fill::default, |border| border.fill.clone()) == wanted {
            return Ok(false);
        }
        let document = self.core.document();
        let section = &document.sections[address.anchor.section];
        if !raw_section_can_rebuild(section, &copy_section_model(section)) || table.common.locked {
            return Err(UnsupportedContent);
        }
        let mut desired = current.unwrap_or_default();
        if desired.raw_data.as_ref().is_some_and(|raw| *raw != serialize_border_fill(&desired)) {
            return Err(UnsupportedContent);
        }
        desired.raw_data = None;
        desired.fill = wanted;
        let mut staged = document.clone();
        let existing = staged.doc_info.border_fills.iter().position(|fill| {
            let mut fill = fill.clone();
            if fill.raw_data.as_ref().is_some_and(|raw| *raw != serialize_border_fill(&fill)) {
                return false;
            }
            fill.raw_data = None;
            fill == desired
        });
        let index = match existing {
            Some(index) => index,
            None => {
                if !doc_info_can_rebuild(document) {
                    return Err(UnsupportedContent);
                }
                staged.doc_info.border_fills.push(desired);
                staged.doc_info.raw_stream_dirty = true;
                staged.doc_info.border_fills.len() - 1
            }
        };
        let id = u16::try_from(index + 1).ok().filter(|&id| id < u16::MAX).ok_or(UnsupportedContent)?;
        let Some(Control::Table(table)) = staged.sections[address.anchor.section].paragraphs.get_mut(address.anchor.paragraph)
            .and_then(|paragraph| paragraph.controls.get_mut(address.control))
        else { return Err(InvalidRange) };
        table.border_fill_id = id;
        staged.sections[address.anchor.section].raw_stream = None;
        let texts: Vec<String> = section.paragraphs.iter().map(|paragraph| paragraph.text.clone()).collect();
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        self.core.set_document(staged);
        // What the dialog reads back must come through both formats unchanged.
        let reads = |candidate: &EngineDocument| (candidate.table_fill_parts(address).ok(), candidate.table_fill_gradient(address).ok());
        let made = reads(self);
        let check = |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
            let same_text = candidate.core.document().sections.get(address.anchor.section)
                .is_some_and(|section| section.paragraphs.iter().map(|paragraph| &paragraph.text).eq(texts.iter()));
            (reads(candidate) == made && same_text).then_some(()).ok_or(EditFailed)
        };
        let verified = (|| {
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                check(&EngineDocument::open(&self.encode(format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?)?;
            }
            Ok(())
        })();
        if verified.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        verified.map(|()| true)
    }

    /// 표/셀 속성's 배경 with 그러데이션: the table takes a two-colour gradation.
    pub(crate) fn set_table_fill_gradient(&mut self, address: TableAddress, gradient: TableGradient) -> Result<bool, EditDocumentError> {
        if !gradient.valid() {
            return Err(EditDocumentError::InvalidRange);
        }
        self.set_table_own_fill(address, Fill { fill_type: FillType::Gradient, gradient: Some(gradient.model()), ..Fill::default() })
    }

    /// The two-colour gradation every cell of a table shares, or `None` when they have none.
    pub(crate) fn table_fill_gradient(&self, address: TableAddress) -> Result<Option<TableGradient>, EditDocumentError> {
        use EditDocumentError::UnsupportedContent;
        let fill = self.table_own_fill(address)?;
        match (&fill.fill_type, &fill.gradient) {
            (FillType::Gradient, Some(model)) if fill.solid.is_none() && fill.image.is_none() && fill.alpha == 0 => {
                Ok(Some(TableGradient::from_model(model).ok_or(UnsupportedContent)?))
            }
            (FillType::Gradient, _) => Err(UnsupportedContent),
            _ => Ok(None),
        }
    }

    /// The one fill colour every cell of a table shares (`None` when no cell has a fill); cells
    /// that differ, or a picture or gradation, are not read. A pattern over it reads separately.
    pub(crate) fn table_fill(&self, address: TableAddress) -> Result<Option<[u8; 3]>, EditDocumentError> {
        Ok(self.table_fill_parts(address)?.map(|(face, _)| face))
    }

    /// 무늬 over the fill every cell shares: (무늬 모양 1 가로줄 … 6 격자, 무늬 색), or `None`.
    pub(crate) fn table_fill_pattern(&self, address: TableAddress) -> Result<Option<(u8, [u8; 3])>, EditDocumentError> {
        Ok(self.table_fill_parts(address)?.and_then(|(_, pattern)| pattern))
    }

    /// The (면 색, 무늬) every cell shares; `None` when no cell has a fill.
    #[allow(clippy::type_complexity)]
    fn table_fill_parts(&self, address: TableAddress) -> Result<Option<([u8; 3], Option<(u8, [u8; 3])>)>, EditDocumentError> {
        use EditDocumentError::UnsupportedContent;
        let fill = self.table_own_fill(address)?;
        match (&fill.fill_type, fill.solid) {
            (FillType::None, _) => Ok(None),
            (FillType::Solid, Some(solid))
                if plain_solid(&fill, SolidFill { pattern_type: -1, ..solid }) && (-1..=6).contains(&solid.pattern_type) =>
            {
                let [r, g, b, _] = solid.background_color.to_le_bytes();
                let [pr, pg, pb, _] = solid.pattern_color.to_le_bytes();
                let pattern = (solid.pattern_type >= 1).then_some((solid.pattern_type as u8, [pr, pg, pb]));
                Ok(Some(([r, g, b], pattern)))
            }
            _ => Err(UnsupportedContent),
        }
    }

    /// Reshapes every cell's border and fill with `shape(row, column, border_fill)`, and with `top`
    /// also aligns the cells to the top. False when nothing changed.
    pub(super) fn rework_table_cells(
        &mut self, address: TableAddress, top: bool, shape: &dyn Fn(u16, u16, &mut BorderFill),
    ) -> Result<bool, EditDocumentError> {
        let table = body_table(&self.core, address).ok_or(EditDocumentError::UnsupportedContent)?;
        if !table.zones.is_empty() {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let document = self.core.document();
        let mut info = document.doc_info.clone();
        let mut ids = Vec::with_capacity(table.cells.len());
        let mut appended = Vec::new();
        for cell in &table.cells {
            let current = cell.border_fill_id.checked_sub(1).and_then(|id| info.border_fills.get(usize::from(id)))
                .ok_or(EditDocumentError::UnsupportedContent)?;
            if current.raw_data.as_ref().is_some_and(|raw| *raw != serialize_border_fill(current)) {
                return Err(EditDocumentError::UnsupportedContent);
            }
            let mut desired = current.clone();
            desired.raw_data = None;
            shape(cell.row, cell.col, &mut desired);
            let existing = info.border_fills.iter().position(|border| {
                let mut border = border.clone();
                if border.raw_data.as_ref().is_some_and(|raw| *raw != serialize_border_fill(&border)) {
                    return false;
                }
                border.raw_data = None;
                border == desired
            });
            let index = match existing {
                Some(index) => index,
                None => {
                    info.border_fills.push(desired.clone());
                    appended.push(desired);
                    info.border_fills.len() - 1
                }
            };
            ids.push(u16::try_from(index + 1).ok().filter(|&id| id < u16::MAX).ok_or(EditDocumentError::UnsupportedContent)?);
        }
        if table.cells.iter().zip(&ids).all(|(cell, id)| cell.border_fill_id == *id && (!top || cell.vertical_align == ::rhwp::model::table::VerticalAlign::Top)) {
            return Ok(false);
        }
        if !appended.is_empty() && !doc_info_can_rebuild(document) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let resources = document_resource_state_with_doc_info(document, &info);
        let anchor = address.anchor;
        let section = &document.sections[anchor.section];
        let mut expected = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let Control::Table(model) = &mut expected.paragraphs[anchor.paragraph].controls[address.control] else {
            return Err(EditDocumentError::UnsupportedContent);
        };
        for (cell, id) in model.cells.iter_mut().zip(&ids) {
            cell.border_fill_id = *id;
            if top {
                cell.vertical_align = ::rhwp::model::table::VerticalAlign::Top;
            }
        }
        let neighbors = other_section_state(document, anchor.section);
        // The grid is compared only where it can be measured (a one-page document).
        let bounds = cell_grid_bounds(&self.core, address).ok();
        let cells: Vec<serde_json::Value> = ids.iter().enumerate().map(|(index, id)| serde_json::json!({ "cellIdx": index, "id": id })).collect();
        let payload = serde_json::json!({ "cells": cells }).to_string();
        self.atomic_edit(|core| {
            core.document_mut().doc_info.border_fills.extend(appended);
            core.apply_cell_border_fill_ids_native(anchor.section, anchor.paragraph, address.control, &payload)
                .map_err(|_| EditDocumentError::EditFailed)?;
            for index in 0..if top { ids.len() } else { 0 } {
                core.set_cell_properties_native(anchor.section, anchor.paragraph, address.control, index, r#"{"verticalAlign":0}"#)
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            let document = core.document();
            if section_model_digest(&document.sections[anchor.section]) != section_model_digest(&expected)
                || other_section_state(document, anchor.section) != neighbors
                || document_resource_state(document) != resources
                || (bounds.is_some() && cell_grid_bounds(core, address).ok() != bounds)
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(())
        })?;
        Ok(true)
    }
}

fn set_lines(desired: &mut BorderFill, line: Option<[u8; 3]>) {
    for border in &mut desired.borders {
        *border = match line {
            Some([r, g, b]) => BorderLine { line_type: BorderLineType::Solid, width: 0, color: u32::from_le_bytes([r, g, b, 0]) },
            None => BorderLine { line_type: BorderLineType::None, width: 0, color: 0 },
        };
    }
}

fn plain_solid(fill: &Fill, solid: SolidFill) -> bool {
    fill.fill_type == FillType::Solid && fill.gradient.is_none() && fill.image.is_none()
        && fill.alpha == 0 && solid.pattern_type == -1 && solid.background_color >> 24 == 0
}

pub(super) fn visible_solid_color(core: &DocumentCore, id: u16) -> Option<[u8; 3]> {
    let fill = &core.document().doc_info.border_fills.get(usize::from(id.checked_sub(1)?))?.fill;
    let solid = fill.solid?;
    if !plain_solid(fill, solid) {
        return None;
    }
    let [r, g, b, _] = solid.background_color.to_le_bytes();
    Some([r, g, b])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BodyParagraph, CellTextRange, DocumentFormat, NewDocument, PageLength, PageRange, TextPosition, new_document, open_document};

    #[test]
    fn a033_cell_fill_same_format_and_restore() {
        let mut seed = new_document(NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        let table = seed.insert_table_with_width(TextPosition { paragraph: body, byte: 0 }, 2, 2, PageLength(24000)).unwrap().table;
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let neighbor = CellParagraph { column: 1, ..cell };
        for (paragraph, text) in [(cell, "Target"), (neighbor, "Adjacent")] {
            seed.replace_cell_text(CellTextRange { paragraph, bytes: 0..0 }, text).unwrap();
        }
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut editor = open_document(&seed.encode(format).unwrap()).unwrap();
            let original = editor.encode(format).unwrap();
            let old = editor.checkpoint().unwrap();
            let original_fill = editor.cell_fill(cell);
            assert_eq!(original_fill, Ok(None), "{format:?}");
            let original_id = resolve_cell_paragraph(&editor.inner.core, cell).unwrap().cell.border_fill_id;
            let neighbor_id = resolve_cell_paragraph(&editor.inner.core, neighbor).unwrap().cell.border_fill_id;
            assert_eq!(original_id, neighbor_id);
            let original_borders = editor.inner.core.document().doc_info.border_fills.clone();
            let baseline = editor.layout(PageRange(0..1)).unwrap().pages.remove(0);
            let color = Some([18, 116, 177]);
            assert_eq!(editor.set_cell_fill(cell, color), Ok(true), "{format:?}");
            let mut reopened = open_document(&editor.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.cell_fill(cell), Ok(color), "{format:?}");
            assert_eq!(reopened.cell_fill(neighbor), Ok(None));
            let changed = resolve_cell_paragraph(&reopened.inner.core, cell).unwrap().cell.border_fill_id;
            assert_ne!(changed, original_id);
            let fills = &reopened.inner.core.document().doc_info.border_fills;
            assert_eq!(&fills[..original_borders.len()], &original_borders);
            let mut comparable = fills[usize::from(changed - 1)].clone();
            let untouched = &fills[usize::from(original_id - 1)];
            comparable.raw_data.clone_from(&untouched.raw_data);
            comparable.fill = untouched.fill.clone();
            assert_eq!(&comparable, untouched);
            let painted = reopened.layout(PageRange(0..1)).unwrap().pages.remove(0);
            assert_eq!(painted.table_cells, baseline.table_cells);
            assert_eq!(painted.text, baseline.text);
            assert_eq!(painted.cell_backgrounds, vec![(baseline.table_cells[0].bounds, color.unwrap())]);
            assert_eq!(reopened.set_cell_fill(cell, None), Ok(true), "{format:?}");
            let restored = open_document(&reopened.encode(format).unwrap()).unwrap();
            assert_eq!(restored.cell_fill(cell), Ok(None));
            assert!(restored.layout(PageRange(0..1)).unwrap().pages[0].cell_backgrounds.is_empty());
            assert_eq!(resolve_cell_paragraph(&restored.inner.core, cell).unwrap().cell.border_fill_id, original_id);
            editor.restore_checkpoint(&old).unwrap();
            assert_eq!(editor.encode(format).unwrap(), original);
        }
        let index = resolve_cell_paragraph(&seed.inner.core, neighbor).unwrap().index;
        seed.inner.core.set_cell_properties_native(0, 0, table.control, index, r#"{"cellProtect":true}"#).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut doc = open_document(&seed.encode(format).unwrap()).unwrap();
            let before = doc.encode(format).unwrap();
            assert_eq!(doc.set_cell_fill(neighbor, Some([18, 116, 177])), Err(EditDocumentError::UnsupportedContent));
            assert_eq!(doc.encode(format).unwrap(), before);
        }
    }
}

#[cfg(test)]
mod borderless_tests {
    use super::*;
    use crate::{BodyParagraph, DocumentFormat, NewDocument, TextPosition, new_document, open_document};

    #[test]
    fn label_tables_lose_every_border_and_keep_it_after_saving() {
        let mut seed = new_document(NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        seed.apply(crate::DocumentEdit::InsertTable { at: TextPosition { paragraph: body, byte: 0 }, rows: 2, columns: 2 }).unwrap();
        let table = seed.tables_in_paragraph(body).unwrap()[0];
        assert_eq!(seed.make_label_table(table, None), Ok(true));
        assert_eq!(seed.make_label_table(table, None), Ok(false));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&seed.encode(format).unwrap()).unwrap();
            let model = body_table(&reopened.inner.core, table).unwrap();
            for cell in &model.cells {
                let border = &reopened.inner.core.document().doc_info.border_fills[usize::from(cell.border_fill_id - 1)];
                assert!(border.borders.iter().all(|line| line.line_type == BorderLineType::None), "{format:?}");
            }
        }
    }
}

#[cfg(test)]
mod label_sheet_tests {
    use ::rhwp::model::table::VerticalAlign;

    use super::super::body_table;
    use crate::{BodyParagraph, DocumentFormat, NewDocument, PageLength, TextPosition, new_document, open_document};

    #[test]
    fn a_label_sheet_table_takes_size_borders_and_top_alignment() {
        let mut seed = new_document(NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        seed.apply(crate::DocumentEdit::InsertTable { at: TextPosition { paragraph: body, byte: 0 }, rows: 4, columns: 2 }).unwrap();
        let table = seed.tables_in_paragraph(body).unwrap()[0];
        seed.make_label_table(table, None).unwrap();
        for row in 0..4 {
            for column in 0..2 {
                seed.set_table_cell_size(table, (row, column), (PageLength(18000), PageLength(12000))).unwrap();
            }
        }
        for column in 0..2 {
            seed.set_table_cell_size(table, (3, column), (PageLength(18000), PageLength(8000))).unwrap();
        }
        // The core leaves its default line height per row in the table height, which the last row
        // absorbs; shortening that row by it gives an exact grid.
        let grid = super::super::cell_bold::cell_grid_bounds(&seed.inner.core, table).unwrap();
        assert!((grid[0].height - 640.0).abs() < 0.5 && grid[1..].iter().all(|cell| (cell.height - 160.0).abs() < 0.5), "{grid:?}");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&seed.encode(format).unwrap()).unwrap();
            let model = body_table(&reopened.inner.core, table).unwrap();
            assert!(model.cells.iter().all(|cell| cell.vertical_align == VerticalAlign::Top), "{format:?}");
        }
    }
}

#[cfg(test)]
mod look_tests {
    use super::super::{EngineDocument, body_table};
    use crate::{BodyParagraph, DocumentFormat, NewDocument, TableAddress, TextPosition, new_document, open_document};

    fn stored_fill(document: &EngineDocument, table: TableAddress, row: u16, column: u16) -> Option<[u8; 3]> {
        let model = body_table(&document.core, table).unwrap();
        let cell = model.cells.iter().find(|cell| (cell.row, cell.col) == (row, column)).unwrap();
        super::visible_solid_color(&document.core, cell.border_fill_id)
    }

    #[test]
    fn a_table_look_fills_by_position_and_survives_saving() {
        let mut seed = new_document(NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        seed.apply(crate::DocumentEdit::InsertTable { at: TextPosition { paragraph: body, byte: 0 }, rows: 4, columns: 3 }).unwrap();
        let table = seed.tables_in_paragraph(body).unwrap()[0];
        let (head, first, band) = ([31, 78, 121], [221, 235, 247], [242, 242, 242]);
        let look = [Some([0, 0, 0]), Some(head), Some(first), Some(band)];
        assert_eq!(seed.set_table_look(table, look), Ok(true));
        assert_eq!(seed.set_table_look(table, look), Ok(false));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut reopened = open_document(&seed.encode(format).unwrap()).unwrap();
            let fill = |row, column| stored_fill(&reopened.inner, table, row, column);
            assert_eq!(fill(0, 0), Some(head), "{format:?}");
            assert_eq!(fill(0, 2), Some(head), "{format:?}");
            assert_eq!(fill(1, 0), Some(first), "{format:?}");
            assert_eq!(fill(1, 1), None, "{format:?}");
            assert_eq!(fill(2, 1), Some(band), "{format:?}");
            assert_eq!(fill(3, 2), None, "{format:?}");
            assert!(reopened.table_cell_edges(table).unwrap().iter().all(|(_, _, edges)| *edges == [true; 4]), "{format:?}");
            // The page paints one background per filled cell: the title row, the first column below it and the band.
            let page = reopened.layout(crate::PageRange(0..1)).unwrap().pages.remove(0);
            assert_eq!(page.cell_backgrounds.len(), 3 + 3 + 2, "{format:?}");
            assert_eq!(page.cell_backgrounds.iter().filter(|(_, color)| *color == head).count(), 3, "{format:?}");
            // The plain look takes every fill away again.
            assert_eq!(reopened.set_table_look(table, [Some([0, 0, 0]), None, None, None]), Ok(true), "{format:?}");
            assert!((0..4).all(|row| (0..3).all(|column| stored_fill(&reopened.inner, table, row, column).is_none())), "{format:?}");
        }
    }
}

#[cfg(test)]
mod label_page_tests {
    use crate::{BodyParagraph, NewDocument, TextPosition, new_document};

    #[test]
    fn splitting_after_a_label_table_keeps_it_borderless() {
        let mut seed = new_document(NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        seed.apply(crate::DocumentEdit::InsertTable { at: TextPosition { paragraph: body, byte: 0 }, rows: 2, columns: 2 }).unwrap();
        let table = seed.tables_in_paragraph(body).unwrap()[0];
        seed.make_label_table(table, None).unwrap();
        assert!(seed.table_cell_edges(table).unwrap().iter().all(|(_, _, edges)| *edges == [false; 4]));
        let next = BodyParagraph { section: 0, paragraph: 1 };
        seed.apply(crate::DocumentEdit::InsertTable { at: TextPosition { paragraph: next, byte: 0 }, rows: 2, columns: 2 }).unwrap();
        let second = seed.tables_in_paragraph(next).unwrap()[0];
        seed.make_label_table(second, None).unwrap();
        assert!(seed.table_cell_edges(table).unwrap().iter().all(|(_, _, edges)| *edges == [false; 4]));
    }
}

#[cfg(test)]
mod pattern_tests {
    use crate::{BodyParagraph, DocumentFormat, EditDocumentError, NewDocument, PageLength, TextPosition, new_document, open_document};

    #[test]
    fn a_patterned_table_fill_survives_both_formats() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 2, 2, PageLength(20000)).unwrap().table;
        assert_eq!(doc.set_table_fill_pattern(table, None, Some((1, [0, 0, 0]))), Err(EditDocumentError::InvalidRange));
        assert_eq!(doc.set_table_fill_pattern(table, Some([255, 255, 255]), Some((7, [0, 0, 0]))), Err(EditDocumentError::InvalidRange));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut copy = open_document(&doc.encode(format).unwrap()).unwrap();
            assert_eq!(copy.set_table_fill_pattern(table, Some([250, 240, 200]), Some((6, [20, 40, 160]))), Ok(true), "{format:?}");
            let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.table_fill(table), Ok(Some([250, 240, 200])), "{format:?}");
            assert_eq!(reopened.table_fill_pattern(table), Ok(Some((6, [20, 40, 160]))), "{format:?}");
            assert_eq!(copy.set_table_fill_pattern(table, Some([250, 240, 200]), Some((6, [20, 40, 160]))), Ok(false));
            // A plain fill takes the pattern away.
            assert_eq!(copy.set_table_fill(table, Some([250, 240, 200])), Ok(true), "{format:?}");
            assert_eq!(copy.table_fill_pattern(table), Ok(None), "{format:?}");
        }
    }
}

#[cfg(test)]
mod gradient_tests {
    use crate::{BodyParagraph, DocumentFormat, EditDocumentError, NewDocument, PageLength, TableGradient, TextPosition, new_document, open_document};

    #[test]
    fn a_gradient_table_fill_survives_both_formats() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let table = doc.insert_table_with_width(TextPosition { paragraph: anchor, byte: 0 }, 2, 2, PageLength(20000)).unwrap().table;
        let gradient = TableGradient { start: [255, 255, 255], end: [30, 60, 200], kind: 2, angle: 45, center_x: 30, center_y: 70, blur: 50, blur_center: 40 };
        assert_eq!(doc.set_table_fill_gradient(table, TableGradient { kind: 5, ..gradient }), Err(EditDocumentError::InvalidRange));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut copy = open_document(&doc.encode(format).unwrap()).unwrap();
            assert_eq!(copy.set_table_fill_gradient(table, gradient), Ok(true), "{format:?}");
            let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.table_fill_gradient(table), Ok(Some(gradient)), "{format:?}");
            assert!(reopened.table_fill(table).is_err(), "a gradation is not a plain colour");
            assert_eq!(copy.set_table_fill_gradient(table, gradient), Ok(false));
            // A plain colour takes the gradation away.
            assert_eq!(copy.set_table_fill(table, Some([250, 240, 200])), Ok(true), "{format:?}");
            assert_eq!(copy.table_fill_gradient(table), Ok(None), "{format:?}");
        }
    }
}
