//! 표 나누기 (Ctrl+N,A) of a table inside a cell, as Hangul 2024 does it (12-17, private COM
//! instance, a 4×2 table in a cell of a 4×2 table split above its third row): the caret row
//! starts a second table in a new cell paragraph right after the first table's, both tables keep
//! the first table's properties and width, each stores the height of its rows (2564 for two rows),
//! the cell's lines follow one another (0, 3130, 6260) and the outer table grows to the cell.

use super::split::{laid_out_row_heights, splits_like_hangul};
use super::*;
use crate::{DocumentFormat, NestedTableAddress};
use ::rhwp::model::paragraph::Paragraph;

/// The rows, columns, width and cells (place, spans, texts) of a table, to compare one read back.
fn table_shape(table: &Table) -> (u16, u16, u32, Vec<(u16, u16, u16, u16, Vec<String>)>) {
    let cells = table.cells.iter()
        .map(|cell| (cell.row, cell.col, cell.row_span, cell.col_span, cell.paragraphs.iter().map(|paragraph| paragraph.text.clone()).collect()))
        .collect();
    (table.row_count, table.col_count, table.common.width, cells)
}

/// The nested table at `address` and the cell paragraphs around it, read from `core`.
fn nested_cell<'a>(core: &'a DocumentCore, address: NestedTableAddress) -> Option<&'a [Paragraph]> {
    let outer = body_table(core, address.parent.table)?;
    let (_, cell) = super::super::unmerged_cell(outer, address.parent.row, address.parent.column).ok()?;
    Some(&cell.paragraphs)
}

/// The shapes of the tables directly in the cell paragraphs of `address`'s cell, by paragraph.
fn cell_tables(core: &DocumentCore, address: NestedTableAddress) -> Option<Vec<(usize, (u16, u16, u32, Vec<(u16, u16, u16, u16, Vec<String>)>))>> {
    let paragraphs = nested_cell(core, address)?;
    Some(paragraphs.iter().enumerate().flat_map(|(index, paragraph)| {
        paragraph.controls.iter().filter_map(move |control| match control {
            Control::Table(table) => Some((index, table_shape(table))),
            _ => None,
        })
    }).collect())
}

/// Lays the cell's paragraphs from `from` on one below another as Hangul stores them: a paragraph
/// holding only a table that is not 글자처럼 취급 takes the table's height and outer margins
/// (Hangul: 0, 3130, 6260 for two 2564 tables), the others their lines and spacing.
fn follow_lines(paragraphs: &mut [Paragraph], from: usize) {
    let Some(start) = paragraphs.get(from).and_then(|paragraph| paragraph.line_segs.first()).map(|line| line.vertical_pos) else { return };
    let mut position = start;
    for paragraph in paragraphs.iter_mut().skip(from) {
        let Some(first) = paragraph.line_segs.first().map(|line| line.vertical_pos) else { continue };
        for line in &mut paragraph.line_segs {
            line.vertical_pos = line.vertical_pos - first + position;
        }
        let extent = match paragraph.controls.as_slice() {
            [Control::Table(table)] if paragraph.text.is_empty() && !table.common.treat_as_char => {
                Some(i32::from(table.outer_margin_top) + table.common.height as i32 + i32::from(table.outer_margin_bottom)
                    + super::split::caption_extent(table))
            }
            _ => None,
        };
        let Some(last) = paragraph.line_segs.last() else { continue };
        position = match extent {
            Some(extent) => last.vertical_pos + extent,
            None => last.vertical_pos + last.line_height + last.line_spacing,
        };
    }
}

impl EngineDocument {
    /// Splits the table at `address` (in a cell of a body table) above `row` and puts the rows from
    /// `row` on in a new table in a new cell paragraph right after it. Returns where that table is.
    pub(crate) fn split_nested_table_at_row(
        &mut self, address: NestedTableAddress, row: u16,
    ) -> Result<NestedTableAddress, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, ParagraphNotFound, UnsupportedContent};

        let parent = address.parent;
        let anchor = parent.table.anchor;
        let format = match self.opened_format {
            Some(format @ (DocumentFormat::Hwp | DocumentFormat::Hwpx)) => format,
            // A new document is saved as HWPX first.
            None => DocumentFormat::Hwpx,
            _ => return Err(UnsupportedContent),
        };
        let (cell_index, host, nested) = {
            let outer = body_table(&self.core, parent.table).ok_or(ParagraphNotFound)?;
            let (index, cell) = super::super::unmerged_cell(outer, parent.row, parent.column).map_err(|_| ParagraphNotFound)?;
            let host = cell.paragraphs.get(parent.paragraph).ok_or(ParagraphNotFound)?;
            let Some(Control::Table(nested)) = host.controls.get(address.control) else { return Err(ParagraphNotFound) };
            if row == 0 || row >= nested.row_count {
                return Err(InvalidRange);
            }
            // Hangul gives a table in a cell a paragraph of its own (Ctrl+N,T after text splits the
            // paragraph, 12-18); a table in a line of text, which only other programs write, is not
            // split. A caption stays with the first table and tables in the cells go with their
            // rows (12-18).
            if outer.common.locked || cell.cell_protect() || !host.text.is_empty() || host.controls.len() != 1
                || has_unmapped_annotations(host) || !splits_like_hangul(nested, row)
            {
                return Err(UnsupportedContent);
            }
            (index, host.clone(), (**nested).clone())
        };
        let heights = laid_out_row_heights(&nested);
        let sum = |rows: &[u32]| u32::try_from(rows.iter().map(|&height| u64::from(height)).sum::<u64>()).ok().filter(|&height| height <= i32::MAX as u32 / 2);
        let (Some(front_height), Some(rear_height)) = (sum(&heights[..usize::from(row)]), sum(&heights[usize::from(row)..])) else {
            return Err(UnsupportedContent);
        };
        let resources = document_resource_state(self.core.document());
        let neighbors = other_section_state(self.core.document(), anchor.section);
        let before_cell = cell_tables(&self.core, address).ok_or(EditFailed)?;
        let rear = NestedTableAddress { parent: crate::CellParagraph { paragraph: parent.paragraph + 1, ..parent }, control: 0 };

        self.atomic_edit(|core| {
            // The engine splits tables in the body: split a copy of the nested table placed in a
            // paragraph after the last one (its new table takes an instance ID unused in the
            // document), then take both tables into the cell.
            let original = core.document().clone();
            let mut scratch = original.clone();
            let section = scratch.sections.get_mut(anchor.section).ok_or(EditFailed)?;
            let temporary = section.paragraphs.len();
            section.paragraphs.push(host.clone());
            section.raw_stream = None;
            core.set_document(scratch);
            core.split_table_native_with_gap(anchor.section, temporary, address.control, row, false, Some((front_height, rear_height)))
                .map_err(|_| split_failed(77))?;
            let (front, back) = {
                let paragraphs = &core.document().sections[anchor.section].paragraphs;
                match (paragraphs.get(temporary).map(|p| p.controls.as_slice()), paragraphs.get(temporary + 1).map(|p| p.controls.as_slice())) {
                    (Some([Control::Table(front)]), Some([Control::Table(back)])) if paragraphs.len() == temporary + 2 => {
                        ((**front).clone(), (**back).clone())
                    }
                    _ => return Err(split_failed(83)),
                }
            };
            if core.document().doc_info.border_fills.len() != original.doc_info.border_fills.len() {
                return Err(split_failed(87));
            }
            let mut staged = original;
            let section = staged.sections.get_mut(anchor.section).ok_or(EditFailed)?;
            let Some(Control::Table(outer)) = section.paragraphs.get_mut(anchor.paragraph).and_then(|p| p.controls.get_mut(parent.table.control)) else {
                return Err(EditFailed);
            };
            let cell = outer.cells.get_mut(cell_index).ok_or(EditFailed)?;
            let mut rear_host = host.clone();
            rear_host.controls = vec![Control::Table(Box::new(back))];
            cell.paragraphs[parent.paragraph].controls[address.control] = Control::Table(Box::new(front));
            cell.paragraphs.insert(parent.paragraph + 1, rear_host);
            follow_lines(&mut cell.paragraphs, parent.paragraph);
            super::super::table_in_cell::grow_to_content(outer);
            section.raw_stream = None;
            core.set_document(staged);

            if document_resource_state(core.document()) != resources || other_section_state(core.document(), anchor.section) != neighbors {
                return Err(split_failed(104));
            }
            let mut expected = before_cell.clone();
            let position = expected.iter().position(|(index, _)| *index == parent.paragraph).ok_or(EditFailed)?;
            let (_, shape) = expected.remove(position);
            let cells = |from: u16, to: u16| shape.3.iter().filter(|cell| (from..to).contains(&cell.0))
                .map(|cell| (cell.0 - from, cell.1, cell.2, cell.3, cell.4.clone())).collect::<Vec<_>>();
            for entry in &mut expected {
                if entry.0 > parent.paragraph {
                    entry.0 += 1;
                }
            }
            expected.insert(position, (parent.paragraph + 1, (nested.row_count - row, nested.col_count, nested.common.width, cells(row, nested.row_count))));
            expected.insert(position, (parent.paragraph, (row, nested.col_count, nested.common.width, cells(0, row))));
            let check = |core: &DocumentCore| cell_tables(core, address).as_ref() == Some(&expected);
            if !check(core) {
                return Err(split_failed(121));
            }
            let output = match format {
                DocumentFormat::Hwp => core.export_hwp_with_adapter_snapshot_with_report(),
                _ => core.export_hwpx_native_with_report(),
            }.map_err(|_| split_failed(125))?;
            if !output.content_loss().is_empty() {
                return Err(split_failed(127));
            }
            let saved = EngineDocument::open(&output.into_bytes()).map_err(|_| split_failed(129))?;
            if !check(&saved.core) || saved.core.page_count() != core.page_count() {
                return Err(split_failed(131));
            }
            let heights_of = |core: &DocumentCore| nested_cell(core, address).map(|paragraphs| {
                paragraphs.iter().flat_map(|paragraph| paragraph.controls.iter()).filter_map(|control| match control {
                    Control::Table(table) => Some(table.common.height),
                    _ => None,
                }).collect::<Vec<_>>()
            });
            if heights_of(&saved.core) != heights_of(core) {
                return Err(split_failed(139));
            }
            Ok(rear)
        })
    }
}

/// [`EditDocumentError::EditFailed`], telling a test run which check refused the split.
fn split_failed(line: u32) -> EditDocumentError {
    #[cfg(test)]
    eprintln!("nested split refused at split_nested.rs:{line}");
    #[cfg(not(test))]
    let _ = line;
    EditDocumentError::EditFailed
}

#[cfg(test)]
mod tests {
    use crate::{new_document, open_document, BodyParagraph, CellParagraph, CellTextPosition, DocumentFormat, EditDocumentError, NewDocument, PageLength, TextPosition};
    use ::rhwp::model::control::Control;

    const FORMATS: [DocumentFormat; 2] = [DocumentFormat::Hwp, DocumentFormat::Hwpx];

    /// The tables directly in a cell's paragraphs: (paragraph, rows, height).
    fn cell_tables(document: &crate::Document, cell: CellParagraph) -> Vec<(usize, u16, u32)> {
        let outer = super::body_table(&document.inner.core, cell.table).unwrap();
        let found = outer.cells.iter().find(|found| (found.row, found.col) == (cell.row, cell.column)).unwrap();
        found.paragraphs.iter().enumerate().flat_map(|(index, paragraph)| paragraph.controls.iter().filter_map(move |control| match control {
            Control::Table(table) => Some((index, table.row_count, table.common.height)),
            _ => None,
        })).collect()
    }

    /// Hangul 2024 (12-17, private COM instance) split a 4×2 table in cell (1,0) of a 4×2 table
    /// above its third row: the second table in a new cell paragraph right after the first table's,
    /// both 2564 tall (two 1282 rows), the cell's lines at 0, 3130 and 6260, the outer table 11388
    /// tall. Jueony splits Hangul's own file and a table it made in a cell alike, live and saved.
    #[test]
    fn a_table_in_a_cell_splits_into_the_next_cell_paragraph_like_hanguls() {
        let hangul = open_document(include_bytes!("../../../tests/fixtures/hangul-table-split-nested-at-three.hwp")).unwrap();
        let outer = hangul.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 0 }).unwrap()[0];
        let holder = CellParagraph { table: outer, row: 1, column: 0, paragraph: 0 };
        assert_eq!(cell_tables(&hangul, holder), [(0, 2, 2564), (1, 2, 2564)]);
        let lines = |document: &crate::Document, holder: CellParagraph| {
            let outer = super::body_table(&document.inner.core, holder.table).unwrap();
            let cell = outer.cells.iter().find(|cell| (cell.row, cell.col) == (1, 0)).unwrap();
            (cell.paragraphs.iter().map(|paragraph| paragraph.line_segs[0].vertical_pos).collect::<Vec<_>>(), outer.common.height)
        };
        assert_eq!(lines(&hangul, holder), (vec![0, 3130, 6260], 11_388));

        let mut seed = new_document(NewDocument::default()).unwrap();
        let table = seed.insert_table_with_width(TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 }, 4, 2, PageLength(41_954)).unwrap().table;
        let cell = CellParagraph { table, row: 1, column: 0, paragraph: 0 };
        let nested = seed.insert_table_in_cell(CellTextPosition { paragraph: cell, byte: 0 }, 4, 2).unwrap();
        for format in FORMATS {
            let mut document = open_document(&seed.encode(format).unwrap()).unwrap();
            let original = document.encode(format).unwrap();
            assert_eq!(document.split_nested_table_at_row(nested, 0), Err(EditDocumentError::InvalidRange), "{format:?}");
            assert_eq!(document.split_nested_table_at_row(nested, 4), Err(EditDocumentError::InvalidRange), "{format:?}");
            let undo = document.inner.checkpoint().unwrap();
            let rear = document.split_nested_table_at_row(nested, 2).unwrap_or_else(|error| panic!("{format:?}: {error:?}"));
            assert_eq!(rear.parent, CellParagraph { paragraph: 1, ..cell }, "{format:?}");
            for (label, document) in [("live", &document), ("saved", &open_document(&document.encode(format).unwrap()).unwrap())] {
                assert_eq!(cell_tables(document, cell), [(0, 2, 2564), (1, 2, 2564)], "{format:?} {label}");
                assert_eq!(lines(document, cell).0, [0, 3130, 6260], "{format:?} {label}");
                assert_eq!(document.nested_tables_in_cell(rear.parent).unwrap(), [rear], "{format:?} {label}");
            }
            document.inner.restore_checkpoint(&undo).unwrap();
            assert_eq!(document.encode(format).unwrap(), original, "{format:?}");
        }
    }

    /// The outer table's height and, for each paragraph of cell (1,0), its line position, text
    /// and tables (rows, height, caption text).
    type CellLayout = (u32, Vec<(i32, String, Vec<(u16, u32, Option<String>)>)>);

    fn cell_layout(document: &crate::Document) -> CellLayout {
        let outer = super::body_table(&document.inner.core, document.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 0 }).unwrap()[0]).unwrap();
        let cell = outer.cells.iter().find(|cell| (cell.row, cell.col) == (1, 0)).unwrap();
        (outer.common.height, cell.paragraphs.iter().map(|paragraph| (
            paragraph.line_segs[0].vertical_pos,
            paragraph.text.clone(),
            paragraph.controls.iter().filter_map(|control| match control {
                Control::Table(table) => Some((table.row_count, table.common.height,
                    table.caption.as_ref().map(|caption| caption.paragraphs.iter().map(|paragraph| paragraph.text.clone()).collect()))),
                _ => None,
            }).collect(),
        )).collect())
    }

    /// Hangul 2024 (12-18, private COM instance) split 4×2 tables in cell (1,0) of a 4×2 table above
    /// their third row: one after a text paragraph (Ctrl+N,T after "pre" gives the table its own
    /// paragraph; lines 0, 1600, 4730, 7860, outer 12988), one with a bottom caption (the caption
    /// stays with the first table; lines 0, 4980, 8110 = 283 + 2564 + 283 + 1000 + 850, outer
    /// 13238), and one holding a 2×2 table in its last row (the inner table goes with its row, the
    /// second table 5694 tall; lines 0, 3130, 9390, outer 14518). Jueony used to refuse the last two;
    /// it now splits Hangul's unsplit files into what Hangul saved, live and saved as HWP and HWPX.
    #[test]
    fn tables_in_cells_with_text_captions_and_tables_split_like_hanguls() {
        let fixtures: [(&str, &[u8], &[u8]); 3] = [
            ("after text", include_bytes!("../../../tests/fixtures/hangul-table-split-nested-after-text-at-three-before.hwp"),
                include_bytes!("../../../tests/fixtures/hangul-table-split-nested-after-text-at-three.hwp")),
            ("caption", include_bytes!("../../../tests/fixtures/hangul-table-split-nested-caption-at-three-before.hwp"),
                include_bytes!("../../../tests/fixtures/hangul-table-split-nested-caption-at-three.hwp")),
            ("holding a table", include_bytes!("../../../tests/fixtures/hangul-table-split-nested-holding-a-table-at-three-before.hwp"),
                include_bytes!("../../../tests/fixtures/hangul-table-split-nested-holding-a-table-at-three.hwp")),
        ];
        for (label, before, after) in fixtures {
            let mut hangul = cell_layout(&open_document(after).unwrap());
            // Hangul's files hold the "@" typed into the second table's first cell after the split.
            for (_, text, _) in &mut hangul.1 {
                *text = text.replace('@', "");
            }
            let lines = hangul.1.iter().map(|paragraph| paragraph.0).collect::<Vec<_>>();
            match label {
                "after text" => assert_eq!((hangul.0, lines.as_slice()), (12_988, &[0, 1600, 4730, 7860][..])),
                "caption" => assert_eq!((hangul.0, lines.as_slice()), (13_238, &[0, 4980, 8110][..])),
                _ => assert_eq!((hangul.0, lines.as_slice()), (14_518, &[0, 3130, 9390][..])),
            }
            for format in FORMATS {
                let mut document = open_document(&open_document(before).unwrap().encode(format).unwrap()).unwrap();
                let outer = document.tables_in_paragraph(BodyParagraph { section: 0, paragraph: 0 }).unwrap()[0];
                let host = usize::from(label == "after text");
                let cell = CellParagraph { table: outer, row: 1, column: 0, paragraph: host };
                let nested = document.nested_tables_in_cell(cell).unwrap()[0];
                let rear = document.split_nested_table_at_row(nested, 2).unwrap_or_else(|error| panic!("{label} {format:?}: {error:?}"));
                assert_eq!(rear.parent, CellParagraph { paragraph: host + 1, ..cell }, "{label} {format:?}");
                for (state, document) in [("live", &document), ("saved", &open_document(&document.encode(format).unwrap()).unwrap())] {
                    let mut ours = cell_layout(document);
                    // The cell texts of the nested tables, with the inner table, read alike.
                    for (_, text, _) in &mut ours.1 {
                        *text = text.replace('@', "");
                    }
                    assert_eq!(ours, hangul, "{label} {format:?} {state}");
                }
            }
        }
    }
}
