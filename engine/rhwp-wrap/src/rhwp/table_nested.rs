use ::rhwp::model::{
    control::Control,
    document::Section,
    raw_provenance::{record_digest, section_model_digest},
    table::Table,
};

use super::preservation::{copy_section_model, document_resource_state, other_section_state, raw_section_can_rebuild};
use super::table_rows::verify_split_page;
use super::table_spans::clear_reflow_state;
use super::{body_table, unmerged_cell, EngineDocument};
use crate::{CellParagraph, DocumentFormat, EditDocumentError, NestedTableAddress, TableStructureError};

impl EngineDocument {
    pub(crate) fn nested_tables_in_cell(
        &self, parent: CellParagraph,
    ) -> Result<Vec<NestedTableAddress>, TableStructureError> {
        let table = body_table(&self.core, parent.table).ok_or(TableStructureError::TableNotFound)?;
        let (_, cell) = unmerged_cell(table, parent.row, parent.column)
            .map_err(|_| TableStructureError::UnsupportedContent)?;
        let paragraph = cell.paragraphs.get(parent.paragraph).ok_or(TableStructureError::TableNotFound)?;
        Ok(paragraph.controls.iter().enumerate().filter_map(|(control, entry)| {
            matches!(entry, Control::Table(_)).then_some(NestedTableAddress { parent, control })
        }).collect())
    }

    pub(crate) fn edit_nested_table_span(
        &mut self, address: NestedTableAddress, row: u16, column: u16, end_column: Option<u16>,
    ) -> Result<(), TableStructureError> {
        use TableStructureError::{TableNotFound, UnsupportedContent, UpdateFailed};

        let (parent_index, end, mut expected_table) = self.plan_nested_span(address, row, column, end_column)?;
        clear_reflow_state(&mut expected_table, (row, column), (row, end));
        let expected_table = record_digest(&expected_table);
        let parent = address.parent;
        let path = [(parent.table.control, parent_index, parent.paragraph), (address.control, 0, 0)];
        let anchor = parent.table.anchor;
        let document = self.core.document();
        let section = &document.sections[anchor.section];
        let mut expected_section = copy_section_model(section);
        if !raw_section_can_rebuild(section, &expected_section) {
            return Err(UnsupportedContent);
        }
        take_nested_table(&mut expected_section, address, parent_index).ok_or(TableNotFound)?;
        let expected_section = section_model_digest(&expected_section);
        let neighbors = other_section_state(document, anchor.section);
        let resources = document_resource_state(document);
        let hwp = self.opened_format == Some(DocumentFormat::Hwp);

        self.atomic_edit(|core| {
            core.reshape_nested_table_cells_native(anchor.section, anchor.paragraph, &path, row, column, end_column)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let document = core.document();
            let mut section = copy_section_model(&document.sections[anchor.section]);
            let mut table = take_nested_table(&mut section, address, parent_index).ok_or(EditDocumentError::EditFailed)?;
            clear_reflow_state(&mut table, (row, column), (row, end));
            if record_digest(&table) != expected_table
                || section_model_digest(&section) != expected_section
                || other_section_state(document, anchor.section) != neighbors
                || document_resource_state(document) != resources
            {
                return Err(EditDocumentError::EditFailed);
            }
            if hwp {
                // The live HWP layout can diverge from its same-format save
                // even when the section and resource digests are preserved.
                let failed = EditDocumentError::EditFailed;
                let output = core.export_hwp_with_adapter_snapshot_with_report().map_err(|_| failed)?;
                if !output.content_loss().is_empty() {
                    return Err(failed);
                }
                let saved = EngineDocument::open(&output.into_bytes()).map_err(|_| failed)?;
                if saved.core.page_count() != 1 || core.page_count() != 1 {
                    return Err(failed);
                }
                verify_split_page(core, &saved)?;
            }
            Ok(())
        }).map_err(|error| match error {
            EditDocumentError::RecoveryFailed => TableStructureError::RecoveryFailed,
            _ => UpdateFailed,
        })
    }

    pub(crate) fn can_edit_nested_table_span(
        &self, address: NestedTableAddress, row: u16, column: u16, end_column: Option<u16>,
    ) -> bool {
        self.plan_nested_span(address, row, column, end_column).is_ok()
    }

    fn plan_nested_span(
        &self, address: NestedTableAddress, row: u16, column: u16, end_column: Option<u16>,
    ) -> Result<(usize, u16, Box<Table>), TableStructureError> {
        use TableStructureError::{TableNotFound, UnsupportedContent};
        if self.opened_format == Some(DocumentFormat::Hwp) && self.core.page_count() != 1 {
            return Err(UnsupportedContent);
        }
        let parent = address.parent;
        let outer = body_table(&self.core, parent.table).ok_or(TableNotFound)?;
        let (parent_index, cell) = unmerged_cell(outer, parent.row, parent.column).map_err(|_| UnsupportedContent)?;
        let Some(Control::Table(table)) = cell.paragraphs.get(parent.paragraph)
            .and_then(|paragraph| paragraph.controls.get(address.control))
        else {
            return Err(TableNotFound);
        };
        if !(1..=50).contains(&table.row_count) || !(1..=20).contains(&table.col_count) {
            return Err(UnsupportedContent);
        }
        let primary = table.cells.iter().find(|cell| cell.row == row && cell.col == column)
            .ok_or(UnsupportedContent)?;
        if primary.row_span != 1 {
            return Err(UnsupportedContent);
        }
        // A one-row table cannot witness any internal column edge hidden by
        // this span. The native split rejects that grid even if the total
        // width divides evenly, so reject it during availability checks too.
        if end_column.is_none() && table.row_count == 1 {
            return Err(UnsupportedContent);
        }
        let end = end_column.or_else(|| column.checked_add(primary.col_span)?.checked_sub(1))
            .filter(|last| column < *last && *last < table.col_count)
            .ok_or(UnsupportedContent)?;
        // The native nested reshape only merges independent cells. The generic
        // table model also accepts fully contained spans, including repeat merges.
        if end_column.is_some() && !(column..=end).all(|col| unmerged_cell(table, row, col).is_ok()) {
            return Err(UnsupportedContent);
        }
        let mut expected_table = table.clone();
        match end_column {
            Some(last) => expected_table.merge_cells(row, column, row, last),
            None => expected_table.split_cell(row, column),
        }.map_err(|_| UnsupportedContent)?;
        Ok((parent_index, end, expected_table))
    }
}

fn take_nested_table(section: &mut Section, address: NestedTableAddress, parent_index: usize) -> Option<Box<Table>> {
    let parent = address.parent;
    let paragraph = section.paragraphs.get_mut(parent.table.anchor.paragraph)?;
    let Control::Table(outer) = paragraph.controls.get_mut(parent.table.control)? else { return None; };
    let cell = outer.cells.get_mut(parent_index)?;
    if (cell.row, cell.col) != (parent.row, parent.column) {
        return None;
    }
    let Control::Table(inner) = cell.paragraphs.get_mut(parent.paragraph)?.controls.get_mut(address.control)?
    else {
        return None;
    };
    Some(std::mem::take(inner))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BodyParagraph, PageRange};

    fn equal_width_seed(witness_row: bool) -> (EngineDocument, NestedTableAddress) {
        let mut doc = EngineDocument::open(include_bytes!(
            "../../../../apps/editor-native/tests/fixtures/g132-nested-span.hwpx"
        )).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        let parent = CellParagraph {
            table: doc.tables_in_paragraph(anchor).unwrap()[0], row: 0, column: 0, paragraph: 1,
        };
        let address = doc.nested_tables_in_cell(parent).unwrap()[0];
        let section = &mut doc.core.document_mut().sections[0];
        section.paragraphs.truncate(1);
        section.raw_stream = None;
        let Control::Table(outer) = &mut section.paragraphs[0].controls[parent.table.control] else { panic!() };
        let Control::Table(inner) = &mut outer.cells[0].paragraphs[parent.paragraph].controls[address.control] else { panic!() };
        for cell in &mut inner.cells {
            cell.width = 9000;
        }
        if !witness_row {
            inner.delete_row(1).unwrap();
        }
        inner.merge_cells(0, 0, 0, 1).unwrap();
        (doc, address)
    }

    #[test]
    fn nested_equal_width_split_requires_witnessed_columns() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let (seed, address) = equal_width_seed(false);
            let mut doc = EngineDocument::open(&seed.encode(format).unwrap()).unwrap();
            let before = doc.encode(format).unwrap();
            let page = doc.layout(PageRange(0..1)).unwrap();
            assert!(!doc.can_edit_nested_table_span(address, 0, 0, None));
            assert_eq!(doc.edit_nested_table_span(address, 0, 0, None), Err(TableStructureError::UnsupportedContent));
            assert_eq!(doc.encode(format).unwrap(), before);
            assert_eq!(doc.layout(PageRange(0..1)).unwrap(), page);
        }
    }

    #[test]
    fn nested_equal_width_split_with_two_witnesses_round_trips() {
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let (seed, address) = equal_width_seed(true);
            let mut doc = EngineDocument::open(&seed.encode(format).unwrap()).unwrap();
            let before = doc.encode(format).unwrap();
            let checkpoint = doc.checkpoint().unwrap();
            let page = doc.layout(PageRange(0..1)).unwrap();
            let neighbor = |layout: &crate::PageLayout| {
                layout.pages[0].text.iter().find(|run| run.text == "이웃셀").unwrap().bounds
            };
            assert!(doc.can_edit_nested_table_span(address, 0, 0, None));
            assert!(!doc.can_edit_nested_table_span(address, 0, 1, None));
            doc.edit_nested_table_span(address, 0, 0, None).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            let edited = doc.encode(format).unwrap();
            let mut reopened = EngineDocument::open(&edited).unwrap();
            let saved = reopened.layout(PageRange(0..1)).unwrap();
            assert_eq!(saved, doc.layout(PageRange(0..1)).unwrap());
            assert_eq!(neighbor(&saved), neighbor(&page));
            let section = &mut reopened.core.document_mut().sections[0];
            let table = take_nested_table(section, address, 0).unwrap();
            let cells: Vec<_> = table.cells.iter().map(|cell| (cell.row, cell.col, cell.col_span, cell.width)).collect();
            assert_eq!(cells, [(0, 0, 1, 9000), (0, 1, 1, 9000), (1, 0, 1, 9000), (1, 1, 1, 9000)]);
            doc.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(doc.encode(format).unwrap(), before);
            assert_eq!(doc.layout(PageRange(0..1)).unwrap(), page);
        }
    }
}
