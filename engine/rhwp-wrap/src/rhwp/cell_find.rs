use super::*;

impl EngineDocument {
    pub(crate) fn replace_cell_ranges(
        &mut self, ranges: &[CellTextRange], replacement: &str,
    ) -> Result<usize, EditDocumentError> {
        let mut ordered: Vec<_> = ranges.iter().collect();
        ordered.sort_unstable_by_key(|range| {
            let cell = range.paragraph;
            let TableAddress { anchor, control } = cell.table;
            (anchor.section, anchor.paragraph, control, cell.row, cell.column, cell.paragraph, Reverse(range.bytes.start))
        });
        if ordered.iter().any(|range| range.bytes.is_empty())
            || ordered.windows(2).any(|pair| {
                pair[0].paragraph == pair[1].paragraph && pair[1].bytes.end > pair[0].bytes.start
            })
        {
            return Err(EditDocumentError::InvalidRange);
        }
        if ordered.is_empty() {
            return Ok(0);
        }
        self.atomic_edit(|core| {
            let mut changed = 0;
            for range in ordered {
                // Search edits use the same stricter eligibility as source enumeration.
                let target = range.paragraph;
                let host = body_paragraph(core, target.table.anchor).ok_or(EditDocumentError::ParagraphNotFound)?;
                let table = body_table(core, target.table).ok_or(EditDocumentError::ParagraphNotFound)?;
                let resolved = resolve_cell_paragraph(core, target)?;
                if table.common.locked || !sources::supports_table_sources(host)
                    || !sources::supports_cell_source(resolved.cell)
                    || !sources::supports_cell_paragraph_source(resolved.paragraph)
                {
                    return Err(EditDocumentError::UnsupportedContent);
                }
                changed += usize::from(Self::replace_cell_text_in(core, range.clone(), replacement)?.changed);
            }
            Ok(changed)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_find_rolls_back_a_later_cell_failure_byte_for_byte() {
        let mut document = EngineDocument::create(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        document.core.create_table_native(0, 0, 0, 1, 3).unwrap();
        let table = document.tables_in_paragraph(anchor).unwrap()[0];
        let cell = |column| CellParagraph { table, row: 0, column, paragraph: 0 };
        let range = |column, bytes| CellTextRange { paragraph: cell(column), bytes };
        for (column, text) in [(0, "한📝한"), (1, "한📝"), (2, "그대로")] {
            document.replace_cell_text(range(column, 0..0), text).unwrap();
        }
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let bytes = document.encode(format).unwrap();
            let mut reopened = EngineDocument::open(&bytes).unwrap();
            let before = reopened.encode(format).unwrap();
            // The first range is replaced before the second splits a UTF-8 scalar and fails.
            assert_eq!(
                reopened.replace_cell_ranges(&[range(1, 4..7), range(0, 0..3)], "가"),
                Err(EditDocumentError::InvalidRange),
            );
            assert_eq!(reopened.encode(format).unwrap(), before);
            assert_eq!(reopened.cell_paragraph_text(cell(0)).unwrap(), "한📝한");
            assert_eq!(reopened.cell_paragraph_text(cell(1)).unwrap(), "한📝");
            assert_eq!(reopened.cell_paragraph_text(cell(2)).unwrap(), "그대로");

            assert_eq!(
                reopened.replace_cell_ranges(&[range(0, 7..10), range(1, 0..3), range(0, 0..3)], "가나"),
                Ok(3),
            );
            let edited = EngineDocument::open(&reopened.encode(format).unwrap()).unwrap();
            assert_eq!(edited.cell_paragraph_text(cell(0)).unwrap(), "가나📝가나");
            assert_eq!(edited.cell_paragraph_text(cell(1)).unwrap(), "가나📝");
            assert_eq!(edited.cell_paragraph_text(cell(2)).unwrap(), "그대로");
        }
    }
}
