//! A plain table cell that holds more than one paragraph, edited as Hangul 2024 edits it (12-16):
//! Enter splits the caret's paragraph, and BackSpace, Delete or typing over a block that crosses
//! paragraphs of the cell joins them in one edit.

use super::sources::{supports_cell_paragraph_source, supports_cell_source, supports_table_sources};
use super::*;

/// The cell's index in its table and its paragraphs' texts, when every paragraph is plain text.
fn plain_cell(core: &DocumentCore, target: CellParagraph) -> Result<(usize, Vec<String>), EditDocumentError> {
    let missing = EditDocumentError::ParagraphNotFound;
    let unsupported = EditDocumentError::UnsupportedContent;
    let host = body_paragraph(core, target.table.anchor).ok_or(missing)?;
    let table = body_table(core, target.table).ok_or(missing)?;
    if !supports_table_sources(host) || table.common.locked {
        return Err(unsupported);
    }
    let (index, cell) = unmerged_cell(table, target.row, target.column)?;
    if !supports_cell_source(cell) {
        return Err(unsupported);
    }
    if target.paragraph >= cell.paragraphs.len() {
        return Err(missing);
    }
    if !cell.paragraphs.iter().all(supports_cell_paragraph_source) {
        return Err(unsupported);
    }
    Ok((index, cell.paragraphs.iter().map(|paragraph| paragraph.text.clone()).collect()))
}

fn same_cell(left: CellParagraph, right: CellParagraph) -> bool {
    left.table == right.table && left.row == right.row && left.column == right.column
}

impl EngineDocument {
    /// Enter in a cell: the caret's paragraph is split there and the caret goes to the start of
    /// the new paragraph after it.
    pub(crate) fn split_cell_paragraph(&mut self, at: CellTextPosition) -> Result<CellTextPosition, EditDocumentError> {
        let target = at.paragraph;
        let (cell_index, texts) = plain_cell(&self.core, target)?;
        let text = &texts[target.paragraph];
        let head = text.get(..at.byte).ok_or(EditDocumentError::InvalidRange)?.to_owned();
        let tail = text[at.byte..].to_owned();
        let offset = head.chars().count();
        let TableAddress { anchor, control } = target.table;
        let next = CellParagraph { paragraph: target.paragraph + 1, ..target };
        self.atomic_edit(|core| {
            core.split_paragraph_in_cell_native(
                anchor.section, anchor.paragraph, control, cell_index, target.paragraph, offset, None,
            ).map_err(|_| EditDocumentError::EditFailed)?;
            let (after_index, after) = plain_cell(core, target).map_err(|_| EditDocumentError::EditFailed)?;
            if after_index != cell_index || after.len() != texts.len() + 1
                || after[target.paragraph] != head || after[next.paragraph] != tail
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(CellTextPosition { paragraph: next, byte: 0 })
        })
    }

    /// Replaces the text from `start` to `end` in one cell with `replacement`, joining the
    /// paragraphs between them; the caret goes after the replacement.
    pub(crate) fn replace_cell_span(
        &mut self, start: CellTextPosition, end: CellTextPosition, replacement: &str,
    ) -> Result<AppliedCellEdit, EditDocumentError> {
        if !same_cell(start.paragraph, end.paragraph)
            || (start.paragraph.paragraph, start.byte) > (end.paragraph.paragraph, end.byte)
        {
            return Err(EditDocumentError::InvalidRange);
        }
        if start.paragraph == end.paragraph {
            return self.replace_cell_text(CellTextRange { paragraph: start.paragraph, bytes: start.byte..end.byte }, replacement);
        }
        let (cell_index, texts) = plain_cell(&self.core, end.paragraph)?;
        let (first, last) = (start.paragraph.paragraph, end.paragraph.paragraph);
        let first_text = &texts[first];
        let last_text = &texts[last];
        let (head, _) = replacement_source(first_text, &(start.byte..first_text.len()), replacement)?;
        last_text.get(..end.byte).ok_or(EditDocumentError::InvalidRange)?;
        let tail = &last_text[end.byte..];
        let expected = format!("{head}{replacement}{tail}");
        let offset = head.chars().count();
        let TableAddress { anchor, control } = start.paragraph.table;
        let delete = |core: &mut DocumentCore, paragraph: usize, from: usize, count: usize| {
            if count == 0 {
                return Ok(());
            }
            core.delete_text_in_cell_native(anchor.section, anchor.paragraph, control, cell_index, paragraph, from, count)
                .map(|_| ()).map_err(|_| EditDocumentError::EditFailed)
        };
        self.atomic_edit(|core| {
            // The selected tail of the first paragraph, the middle paragraphs' text and the
            // selected head of the last; then the emptied paragraphs join the first one.
            delete(core, first, offset, first_text[start.byte..].chars().count())?;
            for paragraph in first + 1..last {
                delete(core, paragraph, 0, texts[paragraph].chars().count())?;
            }
            delete(core, last, 0, last_text[..end.byte].chars().count())?;
            for _ in first..last {
                core.merge_paragraph_in_cell_native(anchor.section, anchor.paragraph, control, cell_index, first + 1)
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            if !replacement.is_empty() {
                core.insert_text_in_cell_native(anchor.section, anchor.paragraph, control, cell_index, first, offset, replacement)
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            let (after_index, after) = plain_cell(core, start.paragraph).map_err(|_| EditDocumentError::EditFailed)?;
            if after_index != cell_index || after.len() != texts.len() - (last - first) || after[first] != expected {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(AppliedCellEdit {
                changed: true,
                caret: CellTextPosition { paragraph: start.paragraph, byte: start.byte + replacement.len() },
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        new_document, open_document, BodyParagraph, CellGeometryError, CellParagraph, CellTextPosition, Document,
        DocumentFormat, NewDocument, PageRange, TableAddress,
    };

    /// A 2×2 table whose first cell holds 가나다 / 라마바사 / 아자, as Hangul's 3-paragraph cell.
    fn three_paragraph_cell() -> (Document, TableAddress) {
        let mut document = new_document(NewDocument::default()).unwrap();
        let anchor = BodyParagraph { section: 0, paragraph: 0 };
        document.inner.core.create_table_native(0, 0, 0, 2, 2).unwrap();
        let table = document.tables_in_paragraph(anchor).unwrap()[0];
        let cell = |paragraph| CellParagraph { table, row: 0, column: 0, paragraph };
        let mut caret = CellTextPosition { paragraph: cell(0), byte: 0 };
        for (index, text) in ["가나다", "라마바사", "아자"].into_iter().enumerate() {
            if index > 0 {
                caret = document.split_cell_paragraph(caret).unwrap();
            }
            caret = document.replace_cell_text(crate::CellTextRange { paragraph: caret.paragraph, bytes: caret.byte..caret.byte }, text)
                .unwrap().caret;
        }
        (document, table)
    }

    fn texts(document: &Document, table: TableAddress) -> Vec<String> {
        (0..8).map_while(|paragraph| {
            document.cell_paragraph_text(CellParagraph { table, row: 0, column: 0, paragraph }).ok().map(str::to_owned)
        }).collect()
    }

    #[test]
    fn enter_splits_a_cell_paragraph_and_every_paragraph_takes_the_caret() {
        let (document, table) = three_paragraph_cell();
        assert_eq!(texts(&document, table), ["가나다", "라마바사", "아자"]);
        let at = |paragraph, byte| CellTextPosition { paragraph: CellParagraph { table, row: 0, column: 0, paragraph }, byte };
        let rects: Vec<_> = (0..3).map(|paragraph| document.cell_caret_rect(at(paragraph, 0)).unwrap()).collect();
        assert!(rects[0].y < rects[1].y && rects[1].y < rects[2].y, "each paragraph is a line below the last: {rects:?}");
        assert!((rects[0].x - rects[1].x).abs() < 0.2);
        // A click on the second paragraph's line puts the caret there.
        let hit = document.hit_test_cell(rects[1].page_index, rects[1].x + 0.5, rects[1].y + rects[1].height / 2.0)
            .unwrap().unwrap();
        assert_eq!(hit.paragraph.paragraph, 1);
        assert_eq!(hit.byte, 0);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let opened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(texts(&opened, table), ["가나다", "라마바사", "아자"], "{format:?}");
            assert!(opened.cell_caret_rect(at(2, "아자".len())).is_ok());
        }
    }

    #[test]
    fn a_span_across_cell_paragraphs_is_replaced_in_one_edit_like_hangul() {
        // Hangul 2024: Shift+↓ from 가|나다 to 라|마바사 then Delete leaves 가마바사 / 아자,
        // typing X instead leaves 가X마바사, and Delete at a paragraph's end joins the next one.
        let at = |table, paragraph, byte| CellTextPosition { paragraph: CellParagraph { table, row: 0, column: 0, paragraph }, byte };
        let (mut document, table) = three_paragraph_cell();
        let edit = document.replace_cell_span(at(table, 0, "가".len()), at(table, 1, "라".len()), "").unwrap();
        assert_eq!(texts(&document, table), ["가마바사", "아자"]);
        assert_eq!(edit.caret, at(table, 0, "가".len()));

        let (mut document, table) = three_paragraph_cell();
        let edit = document.replace_cell_span(at(table, 0, "가".len()), at(table, 2, "아".len()), "X").unwrap();
        assert_eq!(texts(&document, table), ["가X자"]);
        assert_eq!(edit.caret, at(table, 0, "가X".len()));

        // BackSpace at a paragraph start and Delete at its end join the two.
        let (mut document, table) = three_paragraph_cell();
        document.replace_cell_span(at(table, 0, "가나다".len()), at(table, 1, 0), "").unwrap();
        assert_eq!(texts(&document, table), ["가나다라마바사", "아자"]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let opened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(texts(&opened, table), ["가나다라마바사", "아자"], "{format:?}");
        }
        // Ends in another cell or out of order are refused and change nothing.
        let other = CellTextPosition { paragraph: CellParagraph { table, row: 0, column: 1, paragraph: 0 }, byte: 0 };
        assert!(document.replace_cell_span(at(table, 0, 0), other, "").is_err());
        assert!(document.replace_cell_span(at(table, 1, 0), at(table, 0, 0), "").is_err());
        assert_eq!(texts(&document, table), ["가나다라마바사", "아자"]);
        let _ = document.layout(PageRange(0..1)).unwrap();
    }

    #[test]
    fn a_cell_with_a_paragraph_holding_a_table_still_takes_no_caret() {
        let (mut document, table) = three_paragraph_cell();
        let parent = CellParagraph { table, row: 0, column: 0, paragraph: 1 };
        document.insert_table_in_cell(CellTextPosition { paragraph: parent, byte: 0 }, 1, 1).unwrap();
        assert_eq!(document.cell_caret_rect(CellTextPosition { paragraph: CellParagraph { paragraph: 0, ..parent }, byte: 0 }),
            Err(CellGeometryError::UnsupportedContent));
        assert!(document.split_cell_paragraph(CellTextPosition { paragraph: CellParagraph { paragraph: 0, ..parent }, byte: 0 }).is_err());
    }
}
