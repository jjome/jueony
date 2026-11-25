use ::rhwp::model::{
    control::Control,
    raw_provenance::section_model_digest,
    style::{Fill, FillType, SolidFill},
};
use ::rhwp::serializer::doc_info::serialize_border_fill;

use super::{DocumentCore, EngineDocument, body_table, resolve_cell_paragraph};
use super::cell_bold::cell_grid_bounds;
use super::preservation::{copy_section_model, doc_info_can_rebuild, document_resource_state,
    document_resource_state_with_doc_info, other_section_state, raw_section_can_rebuild};
use crate::{CellParagraph, EditDocumentError};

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
