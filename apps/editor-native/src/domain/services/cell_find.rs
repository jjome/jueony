use super::*;

pub enum CellSearchLocation<'a> {
    Direct(CellParagraph),
    Nested(&'a crate::NestedCellAddress),
}

#[derive(Clone, Debug, PartialEq)]
pub struct CellSearchFragment {
    pub page_index: u32,
    pub run: usize,
    pub utf16: Range<u32>,
    pub bounds: crate::PageRect,
}

impl<E: DocumentEngine> Editing<E> {
    pub(crate) fn cell_search_fragments(
        &self, document: &EngineDocument<E>, location: CellSearchLocation<'_>, bytes: Range<usize>,
    ) -> Result<Vec<CellSearchFragment>, DocumentError> {
        self.engine.cell_search_fragments(&document.document, location, bytes)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CellTextMatch {
    pub(crate) version: DocumentVersion,
    range: crate::CellTextRange,
}

impl CellTextMatch {
    pub fn version(&self) -> DocumentVersion {
        self.version
    }

    pub fn range(&self) -> &crate::CellTextRange {
        &self.range
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{open, CellTextRange};

    #[test]
    fn cell_find_keeps_addresses_and_revalidates_a_single_match() {
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let anchor = Paragraph { section: 0, index: 0 };
        let mut version = editor.insert_table(blank, TextPosition { paragraph: anchor, byte: 0 }, 1, 3).unwrap();
        let table = editor.tables(version, anchor).unwrap()[0];
        let cell = |column| CellParagraph { table, row: 0, column, paragraph: 0 };
        for (column, replacement) in [(0, "한📝한"), (1, "한📝"), (2, "옆📝")] {
            let range = CellTextRange { paragraph: cell(column), bytes: 0..0 };
            version = editor.replace_cell_text(ReplaceCellText { version, range, replacement }).unwrap().version;
        }
        let matches = editor.find_cell_text(version, "한").unwrap();
        assert_eq!(matches.version, version);
        assert!(!matches.has_more);
        assert_eq!(matches.matches.iter().map(|found| (found.range.paragraph.column, found.range.bytes.clone()))
            .collect::<Vec<_>>(), [(0, 0..3), (0, 7..10), (1, 0..3)]);
        let first = matches.matches[0].clone();
        let mut invalid = first.clone();
        invalid.range.bytes = 4..7;
        assert_eq!(editor.replace_cell_match(invalid, "한", "가"), Err(DocumentError::InvalidRange));
        let mut other_cell = first.clone();
        other_cell.range.paragraph = cell(2);
        assert_eq!(editor.replace_cell_match(other_cell, "한", "가"), Err(DocumentError::InvalidRange));
        let single = editor.replace_cell_match(first.clone(), "한", "가").unwrap();
        assert_eq!(single.replaced, 1);
        assert_eq!(editor.cell_paragraph(single.version, cell(0)).unwrap(), "가📝한");
        assert_eq!(editor.cell_paragraph(single.version, cell(1)).unwrap(), "한📝");
        assert_eq!(editor.replace_cell_match(first, "가", "나"), Err(DocumentError::StaleVersion));
        let all = editor.replace_all_cell_text(single.version, "한", "나라").unwrap();
        assert_eq!(all.replaced, 2);
        assert_eq!(editor.cell_paragraph(all.version, cell(0)).unwrap(), "가📝나라");
        assert_eq!(editor.cell_paragraph(all.version, cell(1)).unwrap(), "나라📝");
        assert_eq!(editor.cell_paragraph(all.version, cell(2)).unwrap(), "옆📝");
        let undone = editor.undo(all.version).unwrap();
        assert_eq!(editor.cell_paragraph(undone, cell(0)).unwrap(), "가📝한");
        assert_eq!(editor.cell_paragraph(undone, cell(1)).unwrap(), "한📝");
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CellTextMatches {
    pub version: DocumentVersion,
    pub matches: Vec<CellTextMatch>,
    pub has_more: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CellReplacementReceipt {
    pub version: DocumentVersion,
    pub replaced: usize,
}

impl<E: DocumentEngine> Editing<E> {
    pub(crate) fn find_cell_text(
        &self, document: &EngineDocument<E>, needle: &str,
    ) -> Result<CellTextMatches, DocumentError> {
        if needle.is_empty() {
            return Err(DocumentError::InvalidRange);
        }
        let version = document.version();
        let mut matches = Vec::new();
        for location in self.source_locations(document) {
            let DocumentSourceLocation::Cell(paragraph) = location else { continue };
            let text = self.source_text(document, location)?;
            for bytes in crate::search::search_matches(text, needle) {
                if matches.len() == MAX_BODY_MATCHES {
                    return Ok(CellTextMatches { version, matches, has_more: true });
                }
                let range = crate::CellTextRange { paragraph, bytes };
                matches.push(CellTextMatch { version, range });
            }
        }
        Ok(CellTextMatches { version, matches, has_more: false })
    }

    pub(crate) fn replace_cell_match(
        &self, document: &mut EngineDocument<E>, found: CellTextMatch, needle: &str, replacement: &str,
    ) -> Result<CellReplacementReceipt, DocumentError> {
        if found.version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let text = self.source_text(document, DocumentSourceLocation::Cell(found.range.paragraph))?;
        if needle.is_empty() || !text.get(found.range.bytes.clone()).is_some_and(|found| crate::search::matches_search(found, needle)) {
            return Err(DocumentError::InvalidRange);
        }
        self.replace_cell_matches(document, &[found.range], needle, replacement)
    }

    pub(crate) fn replace_all_cell_text(
        &self, document: &mut EngineDocument<E>, version: DocumentVersion, needle: &str, replacement: &str,
    ) -> Result<CellReplacementReceipt, DocumentError> {
        if version != document.version() {
            return Err(DocumentError::StaleVersion);
        }
        let found = self.find_cell_text(document, needle)?;
        if found.has_more {
            return Err(DocumentError::TooManyMatches);
        }
        let ranges: Vec<_> = found.matches.into_iter().map(|found| found.range).collect();
        self.replace_cell_matches(document, &ranges, needle, replacement)
    }

    fn replace_cell_matches(
        &self, document: &mut EngineDocument<E>, ranges: &[crate::CellTextRange], needle: &str, replacement: &str,
    ) -> Result<CellReplacementReceipt, DocumentError> {
        if ranges.is_empty() || needle == replacement {
            return Ok(CellReplacementReceipt { version: document.version(), replaced: 0 });
        }
        let (version, replaced) = self.record_optional_change(document, |engine, document| {
            let count = engine.replace_cell_ranges(document, ranges, replacement)?;
            Ok((count, count != 0))
        })?;
        Ok(CellReplacementReceipt { version, replaced })
    }
}
