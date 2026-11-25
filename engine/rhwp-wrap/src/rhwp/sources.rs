use ::rhwp::model::{control::Control, paragraph::Paragraph, table::Cell};

use super::{body_paragraph, body_table, has_unmapped_annotations, resolve_cell_paragraph,
    supports_plain_body_edit, unmerged_cell, EngineDocument};
use crate::{BodyParagraph, CellParagraph, DocumentSourceLocation, EditDocumentError, SourceReadError, TableAddress};

impl EngineDocument {
    pub(crate) fn source_locations(&self) -> impl Iterator<Item = DocumentSourceLocation> + '_ {
        self.core.document().sections.iter().enumerate().flat_map(|(section, source)| {
            source.paragraphs.iter().enumerate().flat_map(move |(paragraph, host)| {
                let anchor = BodyParagraph { section, paragraph };
                let body = supports_plain_body_edit(host).then_some(DocumentSourceLocation::Body(anchor));
                let tables = supports_table_sources(host).then_some(host.controls.iter().enumerate());
                body.into_iter().chain(tables.into_iter().flatten().flat_map(move |(control, node)| {
                    table_cell_sources(node, TableAddress { anchor, control })
                }))
            })
        })
    }

    pub(crate) fn flat_source_table_size(&self, address: TableAddress, max_cells: usize) -> Option<(u16, u16)> {
        let host = body_paragraph(&self.core, address.anchor)?;
        let table = body_table(&self.core, address)?;
        let (rows, columns) = (table.row_count, table.col_count);
        let cells = usize::from(rows) * usize::from(columns);
        if !supports_table_sources(host) || table.common.locked || cells == 0 || cells > max_cells
            || table.cells.len() != cells || host.controls.iter().filter(|control| matches!(control, Control::Table(_))).count() != 1
        {
            return None;
        }
        let mut seen = std::collections::HashSet::with_capacity(cells);
        for cell in &table.cells {
            if cell.row >= rows || cell.col >= columns || cell.row_span != 1 || cell.col_span != 1
                || !seen.insert((cell.row, cell.col)) || !supports_cell_source(cell)
                || !matches!(cell.paragraphs.as_slice(), [paragraph] if supports_cell_paragraph_source(paragraph))
            {
                return None;
            }
        }
        Some((rows, columns))
    }

    pub(crate) fn source_text(&self, location: DocumentSourceLocation) -> Result<&str, SourceReadError> {
        let missing = SourceReadError::NotFound;
        let unsupported = SourceReadError::UnsupportedContent;
        let text = match location {
            DocumentSourceLocation::Body(address) => {
                let paragraph = body_paragraph(&self.core, address).ok_or(missing)?;
                if !supports_plain_body_edit(paragraph) {
                    return Err(unsupported);
                }
                &paragraph.text
            }
            DocumentSourceLocation::Cell(address) => {
                let host = body_paragraph(&self.core, address.table.anchor).ok_or(missing)?;
                let table = body_table(&self.core, address.table).ok_or(missing)?;
                if !supports_table_sources(host) || table.common.locked {
                    return Err(unsupported);
                }
                let resolved = resolve_cell_paragraph(&self.core, address).map_err(|error| match error {
                    EditDocumentError::ParagraphNotFound => missing,
                    _ => unsupported,
                })?;
                if !supports_cell_source(resolved.cell) || !supports_cell_paragraph_source(resolved.paragraph) {
                    return Err(unsupported);
                }
                &resolved.paragraph.text
            }
        };
        Ok(text.as_str())
    }
}

pub(super) fn supports_table_sources(host: &Paragraph) -> bool {
    !has_unmapped_annotations(host) && !host.text.chars().any(char::is_control)
        && host.controls.iter().all(|control| {
            matches!(control, Control::SectionDef(_) | Control::ColumnDef(_) | Control::Table(_))
        })
}

pub(super) fn supports_cell_source(cell: &Cell) -> bool {
    !cell.cell_protect() && !cell.editable_in_form() && cell.field_name.is_none()
        && cell.text_direction == 0
}

pub(super) fn supports_cell_paragraph_source(paragraph: &Paragraph) -> bool {
    paragraph.controls.is_empty() && supports_plain_body_edit(paragraph)
}

fn table_cell_sources(node: &Control, address: TableAddress) -> impl Iterator<Item = DocumentSourceLocation> + '_ {
    let mut cells = Vec::new();
    if let Control::Table(table) = node {
        if !table.common.locked {
            cells.extend(table.cells.iter().enumerate().filter_map(|(index, cell)| {
                let canonical = unmerged_cell(table, cell.row, cell.col).is_ok_and(|(owner, _)| owner == index);
                (canonical && supports_cell_source(cell)).then_some(cell)
            }));
            cells.sort_unstable_by_key(|cell| (cell.row, cell.col));
        }
    }
    cells.into_iter().flat_map(move |cell| {
        cell.paragraphs.iter().enumerate().filter_map(move |(paragraph, source)| {
            supports_cell_paragraph_source(source).then_some(DocumentSourceLocation::Cell(CellParagraph {
                table: address, row: cell.row, column: cell.col, paragraph,
            }))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::rhwp::model::raw_provenance::bytes_digest;
    use crate::{new_document, open_document, DocumentFormat, NewDocument};

    const FIRST: BodyParagraph = BodyParagraph { section: 0, paragraph: 0 };

    #[test]
    fn protected_merged_and_nested_anchors_never_expose_text_even_if_requested_directly() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let core = &mut document.inner.core;
        core.create_table_native(0, 0, 0, 3, 3).unwrap();
        let control = core.document().sections[0].paragraphs[0].controls.iter().position(|node| matches!(node, Control::Table(_))).unwrap();
        core.insert_text_in_cell_native(0, 0, control, 2, 0, 0, "보호된 글자").unwrap();
        core.set_cell_properties_native(0, 0, control, 2, r#"{"cellProtect":true}"#).unwrap();
        core.insert_text_in_cell_native(0, 0, control, 4, 0, 0, "직속 셀🙂").unwrap();
        core.merge_table_cells_native(0, 0, control, 0, 0, 0, 1).unwrap();
        let host = &mut core.document_mut().sections[0].paragraphs[0];
        let Control::Table(table) = &mut host.controls[control] else { panic!("missing table") };
        let mut nested = table.clone();
        nested.cells.iter_mut().for_each(|cell| cell.set_cell_protect(false));
        let index = table.cell_index_at(2, 0).unwrap();
        let paragraph = &mut table.cells[index].paragraphs[0];
        paragraph.controls.push(Control::Table(nested));
        paragraph.align_ctrl_data_records();
        paragraph.char_count += 8;

        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = document.encode(format).unwrap();
            let input_digest = bytes_digest(&bytes);
            let reopened = open_document(&bytes).unwrap();
            let before_read = bytes_digest(&reopened.encode(format).unwrap());
            let table = reopened.tables_in_paragraph(FIRST).unwrap()[0];
            let location = |row, column| DocumentSourceLocation::Cell(CellParagraph { table, row, column, paragraph: 0 });
            let listed: Vec<_> = reopened.source_locations().collect();
            assert!(listed.contains(&location(1, 1)));
            assert_eq!(reopened.source_text(location(1, 1)), Ok("직속 셀🙂"));
            for blocked in [location(0, 0), location(0, 1), location(0, 2), location(2, 0)] {
                assert!(!listed.contains(&blocked));
                assert_eq!(reopened.source_text(blocked), Err(SourceReadError::UnsupportedContent));
            }
            let cell = CellParagraph { table, row: 0, column: 2, paragraph: 0 };
            assert_eq!(reopened.cell_paragraph_text(cell).unwrap(), "보호된 글자");
            assert_eq!(bytes_digest(&reopened.encode(format).unwrap()), before_read);
            assert_eq!(bytes_digest(&bytes), input_digest);
        }
    }
}
