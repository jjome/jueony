use super::preservation::{copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild};
use super::table_rows::{simple_table_anchor, supports_simple_table_grid, take_table};
use super::{body_table, page_rect, Control, DocumentCore, EngineDocument, RenderNode, RenderNodeType};
use crate::{CellPadding, DocumentFormat, EditDocumentError, Rect, TableAddress};
use ::rhwp::model::Padding;
use ::rhwp::model::{raw_provenance::{record_digest, section_model_digest}, table::Table};

impl EngineDocument {
    pub(super) fn padding_table(&self, address: TableAddress) -> Result<&Table, EditDocumentError> {
        // A new document (no opened format) saves as HWPX by default and is checked the same way.
        let table = self.simple_geometry_table(address)?;
        if !matches!(self.opened_format, Some(DocumentFormat::Hwpx) | None) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        Ok(table)
    }

    pub(super) fn simple_geometry_table(&self, address: TableAddress) -> Result<&Table, EditDocumentError> {
        let table = body_table(&self.core, address).ok_or(EditDocumentError::InvalidRange)?;
        // A caption under the table or 셀 간격 leaves its margins and padding as they are.
        let uncaptioned = || { let mut copy = table.clone(); copy.caption = None; copy.cell_spacing = 0; copy };
        // Hangul 2024 keeps the gaps of 셀 간격 in the table's size (12-23); a table Jueony saved
        // before did not. Either is read: the size without its gaps is the one the cells add up to.
        let ungapped = || {
            let mut copy = uncaptioned();
            let gaps = |tracks: u16| u32::try_from(i64::from(table.cell_spacing) * (i64::from(tracks) + 1)).unwrap_or(0);
            copy.common.width = copy.common.width.saturating_sub(gaps(table.col_count));
            copy.common.height = copy.common.height.saturating_sub(gaps(table.row_count));
            copy
        };
        if table.cells.len() > 200
            || table.common.allow_overlap || !simple_table_anchor(&self.core, address)
            || !(if table.caption.is_some() || table.cell_spacing != 0 {
                supports_simple_table_grid(&uncaptioned()) || (table.cell_spacing != 0 && supports_simple_table_grid(&ungapped()))
            } else { supports_simple_table_grid(table) })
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

    fn default_padding_table(&self, address: TableAddress) -> Result<&Table, EditDocumentError> {
        if self.opened_format != Some(DocumentFormat::Hwp) {
            return self.padding_table(address);
        }
        let table = self.simple_geometry_table(address)?;
        let section = &self.core.document().sections[address.anchor.section];
        if self.core.page_count() != 1 || table.row_count != 2 || table.col_count != 2
            || self.core.document().sections.len() != 1
            || self.core.document().sections.iter().any(|section| section.section_def.line_numbers != Default::default())
            || !raw_section_can_rebuild(section, &copy_section_model(section))
            || super::table_rows::simple_grid_page(&self.core, address, 2, 2)? != Some(0)
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        Ok(table)
    }

    pub(crate) fn table_default_padding(&self, address: TableAddress) -> Result<[i16; 4], EditDocumentError> {
        let padding = &self.default_padding_table(address)?.padding;
        Ok([padding.left, padding.right, padding.top, padding.bottom])
    }

    pub(crate) fn set_table_default_padding(&mut self, address: TableAddress, units: [i16; 4]) -> Result<(), EditDocumentError> {
        let old = self.table_default_padding(address)?;
        if old == units {
            return Ok(());
        }
        let table = self.default_padding_table(address)?;
        let [left, right, top, bottom] = units;
        let horizontal = i32::from(left) + i32::from(right);
        if units.iter().any(|value| !(0..=28346).contains(value))
            || table.cells.iter().any(|cell| !cell.apply_inner_margin && i64::from(cell.width) <= i64::from(horizontal))
        {
            return Err(EditDocumentError::InvalidRange);
        }
        let mut expected = table.clone();
        expected.padding = Padding { left, right, top, bottom };
        // A table as tall as its drawn rows stays so: Hangul 2024 (12-23) stores the new height
        // when the margins make the rows taller (3846 becomes 5124 for 1 mm and 1.5 mm).
        let section = address.anchor.section;
        let drawn = |table: &Table| self.core.measure_table_rows_native(section, table).map(|rows| rows.iter().sum::<u32>());
        if drawn(table) == Some(table.common.height) {
            if let Some(height) = drawn(&expected) {
                expected.common.height = height;
                super::table_shape::store_common(&mut expected);
                if expected.raw_ctrl_seal.is_some() {
                    expected.raw_ctrl_seal = Some(record_digest(&expected.common));
                }
            }
        }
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
        let (expected_height, expected_raw, expected_seal) = (expected.common.height, expected.raw_ctrl_data.clone(), expected.raw_ctrl_seal);
        let section_index = address.anchor.section;
        let paragraph = address.anchor.paragraph;
        let control = address.control;
        let hwp = cell.is_none() && self.opened_format == Some(DocumentFormat::Hwp);
        let stable = if hwp { Some(hwp_layout(&self.core, address, &expected, false)?) } else { None };
        self.apply_table_geometry(address, expected, reflowed, |core| {
            if let Some(index) = cell {
                core.set_cell_properties_native(section_index, paragraph, control, index, properties).map_err(|_| EditFailed)?;
            } else {
                core.set_table_properties_native(section_index, paragraph, control, properties).map_err(|_| EditFailed)?;
                // The table setter synchronizes two independent HWPX attribute fields.
                let Control::Table(table) = &mut core.document_mut().sections[section_index].paragraphs[paragraph].controls[control]
                    else { return Err(EditFailed); };
                table.common.attr = expected_attr;
                table.common.height = expected_height;
                table.raw_ctrl_data = expected_raw;
                table.raw_ctrl_seal = expected_seal;
            }
            if let Some(stable) = &stable {
                let table = body_table(core, address).ok_or(EditFailed)?;
                let live = hwp_layout(core, address, table, false)?;
                if &live != stable {
                    return Err(EditDocumentError::UnsupportedContent);
                }
                let encoded = core.export_hwp_with_adapter_snapshot_with_report().map_err(|_| EditFailed)?;
                if !encoded.content_loss().is_empty() {
                    return Err(EditDocumentError::UnsupportedContent);
                }
                let reopened = EngineDocument::open(&encoded.into_bytes()).map_err(|_| EditFailed)?;
                let restored = reopened.default_padding_table(address)?;
                if record_digest(&restored.padding) != record_digest(&table.padding)
                    || hwp_layout(core, address, table, true)? != hwp_layout(&reopened.core, address, restored, true)?
                {
                    return Err(EditDocumentError::UnsupportedContent);
                }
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

#[derive(PartialEq)]
pub(super) struct LayoutEvidence {
    bounds: Vec<Rect>,
    text: Vec<(Rect, f64, String, Option<u32>, Option<u16>)>,
}

pub(super) fn hwp_layout(core: &DocumentCore, address: TableAddress, table: &Table, include_reflow: bool) -> Result<LayoutEvidence, EditDocumentError> {
    use EditDocumentError::{EditFailed, UnsupportedContent};
    if core.page_count() != 1 {
        return Err(UnsupportedContent);
    }
    let rendered = core.build_page_render_tree(0).map_err(|_| EditFailed)?;
    let target = super::table_rows::complete_table_fragment(&rendered.root, address, 2, 2)
        .map_err(|_| UnsupportedContent)?.ok_or(UnsupportedContent)?;
    let mut proof = LayoutEvidence { bounds: Vec::new(), text: Vec::new() };
    fn visit(node: &RenderNode, target: &RenderNode, table: &Table, include_reflow: bool, in_target: bool, reflows: bool, proof: &mut LayoutEvidence) {
        if !node.visible || node.editor_only {
            return;
        }
        let in_target = in_target || std::ptr::eq(node, target);
        let mut reflows = reflows;
        match &node.node_type {
            RenderNodeType::TableCell(cell) if in_target => {
                reflows = table.cell_index_at(cell.row, cell.col)
                    .and_then(|index| table.cells.get(index)).is_some_and(|cell| !cell.apply_inner_margin);
                if include_reflow {
                    proof.bounds.push(page_rect(node.bbox));
                }
            }
            RenderNodeType::TextRun(run) => {
                if include_reflow || !reflows {
                    let mut bounds = page_rect(node.bbox);
                    if in_target && !include_reflow {
                        bounds.y = 0.0;
                    }
                    proof.text.push((bounds, run.baseline, run.text.clone(), run.char_shape_id, run.para_shape_id));
                }
            }
            RenderNodeType::TextLine(_) => {}
            _ if !in_target || include_reflow || std::ptr::eq(node, target) => proof.bounds.push(page_rect(node.bbox)),
            _ => {}
        }
        for child in &node.children {
            visit(child, target, table, include_reflow, in_target, reflows, proof);
        }
    }
    visit(&rendered.root, target, table, include_reflow, false, false, &mut proof);
    Ok(proof)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BodyParagraph, CellParagraph, CellTextRange, NewDocument, PageLength, PageRange, TextPosition, new_document, open_document};

    #[test]
    fn g046_hwp_defaults_preserve_fixed_grid_and_following_text() {
        let mut seed = new_document(NewDocument::default()).unwrap();
        seed.inner.core.insert_text_native(0, 0, 0, "Following").unwrap();
        seed.inner.core.split_paragraph_native(0, 0, 0, None).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        let table = seed.insert_table_with_width(TextPosition { paragraph: body, byte: 0 }, 2, 2, PageLength(24000)).unwrap().table;
        let first = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let custom = CellParagraph { column: 1, ..first };
        for (cell, text) in [(first, "상속 가나다라 마바사 아자차 카타파하 가나다라 마바사"), (custom, "Custom")] {
            let (width, _) = seed.table_cell_size(table, (cell.row, cell.column)).unwrap();
            if cell.column == 0 { seed.set_table_cell_size(table, (0, 0), (width, PageLength(11000))).unwrap(); }
            seed.replace_cell_text(CellTextRange { paragraph: cell, bytes: 0..0 }, text).unwrap();
        }
        let mut seed = open_document(&seed.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        seed.set_table_cell_padding(table, (0, 1), Some([400, 500, 100, 200])).unwrap();
        seed.set_cell_fill(custom, Some([18, 116, 177])).unwrap();
        let mut doc = open_document(&seed.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        let source = doc.encode(DocumentFormat::Hwp).unwrap();
        let checkpoint = doc.checkpoint().unwrap();
        let old = doc.table_default_padding(table).unwrap();
        assert_eq!(doc.table_cell_padding(table, (0, 1)), Err(EditDocumentError::UnsupportedContent));
        let layout = doc.layout(PageRange(0..1)).unwrap().pages.remove(0);
        let custom_lines = super::super::resolve_cell_paragraph(&doc.inner.core, custom).unwrap().paragraph.line_segs.clone();
        let mut line_counts = Vec::new();
        for padding in [[3800, 3900, 200, 150], [0; 4]] {
            assert_eq!(doc.set_table_default_padding(table, padding), Ok(()), "{padding:?}");
            let reopened = open_document(&doc.encode(DocumentFormat::Hwp).unwrap()).unwrap();
            assert_eq!(reopened.table_default_padding(table), Ok(padding));
            let current = reopened.layout(PageRange(0..1)).unwrap().pages.remove(0);
            assert_eq!(current.tables, layout.tables);
            assert_eq!(current.cell_backgrounds[0].1, layout.cell_backgrounds[0].1);
            let run = |page: &crate::Page, text: &str| page.text.iter().find(|run| run.text == text).unwrap().clone();
            assert_eq!(run(&current, "Following"), run(&layout, "Following"));
            let custom_x = |page| run(page, "Custom").bounds.x;
            assert_eq!(custom_x(&current), custom_x(&layout));
            let target = super::super::resolve_cell_paragraph(&reopened.inner.core, first).unwrap();
            line_counts.push(target.paragraph.line_segs.len());
            let untouched = super::super::resolve_cell_paragraph(&reopened.inner.core, custom).unwrap();
            assert!(untouched.cell.apply_inner_margin);
            assert_eq!(record_digest(&untouched.cell.padding), record_digest(&Padding { left: 400, right: 500, top: 100, bottom: 200 }));
            assert_eq!(record_digest(&untouched.paragraph.line_segs), record_digest(&custom_lines));
        }
        assert!(line_counts[0] > line_counts[1], "{line_counts:?}");
        doc.restore_checkpoint(&checkpoint).unwrap();
        assert_eq!(doc.table_default_padding(table), Ok(old));
        assert_eq!(doc.encode(DocumentFormat::Hwp).unwrap(), source);
        assert_eq!(doc.set_table_default_padding(table, [28346, 28346, 0, 0]), Err(EditDocumentError::InvalidRange));
        assert_eq!(doc.encode(DocumentFormat::Hwp).unwrap(), source);
        assert_eq!(doc.set_table_default_padding(table, [3800, 3900, 3000, 3000]), Err(EditDocumentError::UnsupportedContent));
        assert_eq!(doc.encode(DocumentFormat::Hwp).unwrap(), source);
    }
}
