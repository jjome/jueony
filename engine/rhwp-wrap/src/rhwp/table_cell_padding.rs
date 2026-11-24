use super::preservation::{copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild};
use super::table_rows::{simple_table_anchor, supports_simple_table_grid, take_table};
use super::{body_table, Control, EngineDocument};
use crate::{CellPadding, DocumentFormat, EditDocumentError, TableAddress};
use ::rhwp::model::Padding;
use ::rhwp::model::{raw_provenance::{record_digest, section_model_digest}, table::Table};

impl EngineDocument {
    pub(super) fn padding_table(&self, address: TableAddress) -> Result<&Table, EditDocumentError> {
        let table = self.simple_geometry_table(address)?;
        if self.opened_format != Some(DocumentFormat::Hwpx) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        Ok(table)
    }

    pub(super) fn simple_geometry_table(&self, address: TableAddress) -> Result<&Table, EditDocumentError> {
        let table = body_table(&self.core, address).ok_or(EditDocumentError::InvalidRange)?;
        if table.cells.len() > 200
            || table.common.allow_overlap || !simple_table_anchor(&self.core, address)
            || !supports_simple_table_grid(table)
            || table.cells.iter().flat_map(|cell| &cell.paragraphs).any(|paragraph| {
                paragraph.char_shapes.windows(2).any(|pair| pair[0].char_shape_id != pair[1].char_shape_id)
            })
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        Ok(table)
    }

    pub(crate) fn table_cell_padding(&self, address: TableAddress, (row, column): (u16, u16))
        -> Result<CellPadding, EditDocumentError>
    {
        let table = self.padding_table(address)?;
        let index = table.cell_index_at(row, column).ok_or(EditDocumentError::InvalidRange)?;
        let cell = &table.cells[index];
        let defaults = &table.padding;
        let stored = &cell.padding;
        Ok(CellPadding {
            stored: [stored.left, stored.right, stored.top, stored.bottom],
            table_default: [defaults.left, defaults.right, defaults.top, defaults.bottom],
            custom: cell.apply_inner_margin,
        })
    }

    pub(crate) fn set_table_cell_padding(&mut self, address: TableAddress, (row, column): (u16, u16), padding: Option<[i16; 4]>)
        -> Result<(), EditDocumentError>
    {
        use EditDocumentError::InvalidRange;
        let current = self.table_cell_padding(address, (row, column))?;
        if current.custom.then_some(current.stored) == padding {
            return Ok(());
        }
        let table = self.padding_table(address)?;
        let index = table.cell_index_at(row, column).ok_or(InvalidRange)?;
        let [left, right, top, bottom] = padding.unwrap_or(current.table_default);
        if [left, right, top, bottom].iter().any(|&value| !(0..=28346).contains(&value))
            || u32::from(left as u16) + u32::from(right as u16) >= table.cells[index].width
        {
            return Err(InvalidRange);
        }

        let mut expected = table.clone();
        let target = &mut expected.cells[index];
        if let Some([left, right, top, bottom]) = padding {
            target.padding.left = left;
            target.padding.right = right;
            target.padding.top = top;
            target.padding.bottom = bottom;
        }
        target.set_apply_inner_margin(padding.is_some());
        let properties = match padding {
            Some(_) => serde_json::json!({
                "applyInnerMargin": true, "paddingLeft": left, "paddingRight": right,
                "paddingTop": top, "paddingBottom": bottom,
            }),
            None => serde_json::json!({ "applyInnerMargin": false }),
        }.to_string();
        self.apply_padding(address, expected, Some(index), &properties, |cell| cell == index)
    }

    pub(crate) fn table_default_padding(&self, address: TableAddress) -> Result<[i16; 4], EditDocumentError> {
        let padding = &self.padding_table(address)?.padding;
        Ok([padding.left, padding.right, padding.top, padding.bottom])
    }

    pub(crate) fn set_table_default_padding(&mut self, address: TableAddress, units: [i16; 4]) -> Result<(), EditDocumentError> {
        let old = self.table_default_padding(address)?;
        if old == units {
            return Ok(());
        }
        let table = self.padding_table(address)?;
        let [left, right, top, bottom] = units;
        let horizontal = i32::from(left) + i32::from(right);
        if units.iter().any(|value| !(0..=28346).contains(value))
            || table.cells.iter().any(|cell| !cell.apply_inner_margin && i64::from(cell.width) <= i64::from(horizontal))
        {
            return Err(EditDocumentError::InvalidRange);
        }
        let mut expected = table.clone();
        expected.padding = Padding { left, right, top, bottom };
        let width_changed = horizontal != i32::from(old[0]) + i32::from(old[1]);
        let inherits: Vec<_> = table.cells.iter().map(|cell| !cell.apply_inner_margin).collect();
        let properties = serde_json::json!({
            "paddingLeft": left, "paddingRight": right, "paddingTop": top, "paddingBottom": bottom,
        }).to_string();
        self.apply_padding(address, expected, None, &properties, |index| width_changed && inherits[index])
    }

    fn apply_padding(
        &mut self, address: TableAddress, expected: Table, cell: Option<usize>, properties: &str,
        reflowed: impl Fn(usize) -> bool,
    ) -> Result<(), EditDocumentError> {
        use EditDocumentError::EditFailed;
        let expected_attr = expected.common.attr;
        let section_index = address.anchor.section;
        let paragraph = address.anchor.paragraph;
        let control = address.control;
        self.apply_table_geometry(address, expected, reflowed, |core| {
            if let Some(index) = cell {
                core.set_cell_properties_native(section_index, paragraph, control, index, properties).map_err(|_| EditFailed)?;
            } else {
                core.set_table_properties_native(section_index, paragraph, control, properties).map_err(|_| EditFailed)?;
                // The table setter synchronizes two independent HWPX attribute fields.
                let Control::Table(table) = &mut core.document_mut().sections[section_index].paragraphs[paragraph].controls[control]
                    else { return Err(EditFailed); };
                table.common.attr = expected_attr;
            }
            Ok(())
        })
    }

    pub(super) fn apply_table_geometry(
        &mut self, address: TableAddress, mut expected: Table, reflowed: impl Fn(usize) -> bool,
        edit: impl FnOnce(&mut ::rhwp::DocumentCore) -> Result<(), EditDocumentError>,
    ) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, UnsupportedContent};
        let section_index = address.anchor.section;
        let document = self.core.document();
        let section = &document.sections[section_index];
        let mut expected_section = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected_section) {
            return Err(UnsupportedContent);
        }
        take_table(&mut expected_section, address).ok_or(EditFailed)?;
        let expected_section = section_model_digest(&expected_section);
        let neighbors = other_section_state(document, section_index);
        let resources = document_resource_state(document);
        self.atomic_edit(|core| {
            edit(core)?;
            let document = core.document();
            let mut section = copy_section_model(&document.sections[section_index]);
            let actual = take_table(&mut section, address).ok_or(EditFailed)?;
            for (index, (before, after)) in expected.cells.iter_mut().zip(&actual.cells).enumerate() {
                if reflowed(index) {
                    for (before, after) in before.paragraphs.iter_mut().zip(&after.paragraphs) {
                        before.line_segs.clone_from(&after.line_segs);
                        before.source_line_seg_vertical_pos.clone_from(&after.source_line_seg_vertical_pos);
                    }
                }
            }
            if record_digest(&expected) != record_digest(&actual) || section_model_digest(&section) != expected_section
                || other_section_state(document, section_index) != neighbors || document_resource_state(document) != resources
            {
                return Err(EditFailed);
            }
            Ok(())
        })
    }
}
