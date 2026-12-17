//! 각주 in table cells and merged cells, as Hangul 2024 puts them there (12-17, a private COM
//! instance running `InsertFootnote` with the caret in a 2×2 table's cell, in a cell merged over
//! two columns and in one merged over two rows): the footnote goes in at the caret as a mark in
//! the cell paragraph, and the caret walks 0, 1, 9, 10 over `가[각주]나` there as in the body.
//! Text typed in front of the mark goes in front of it, and Backspace right after it asks
//! "지우기" before taking the footnote away.
//!
//! Jueony gives the mark one caret place, in front of it, as its body caret does: text typed there
//! goes in front of the mark, and Delete there meets the footnote (the app asks first). The
//! engine puts the footnote in and takes it out (patch `-zzzc`).

use ::rhwp::model::control::Control;
use ::rhwp::model::paragraph::Paragraph;

use super::{body_paragraph, body_table, caret_cell, EngineDocument};
use super::sources::{supports_cell_source, supports_table_sources};
use crate::{BodyNoteKind, CellParagraph, CellTextPosition, EditDocumentError};

/// The 각주/미주 marks of `paragraph`: (text scalar, control index, kind).
fn note_marks(paragraph: &Paragraph) -> Vec<(usize, usize, BodyNoteKind)> {
    paragraph.controls.iter().zip(paragraph.control_text_positions()).enumerate()
        .filter_map(|(index, (control, position))| match control {
            Control::Footnote(_) => Some((position, index, BodyNoteKind::Footnote)),
            Control::Endnote(_) => Some((position, index, BodyNoteKind::Endnote)),
            _ => None,
        })
        .collect()
}

/// The editable cell paragraph `target` names and its cell index (a merged cell by its first row
/// and column).
fn cell_paragraph(core: &::rhwp::DocumentCore, target: CellParagraph) -> Result<(usize, &Paragraph), EditDocumentError> {
    let missing = EditDocumentError::ParagraphNotFound;
    let host = body_paragraph(core, target.table.anchor).ok_or(missing)?;
    let table = body_table(core, target.table).ok_or(missing)?;
    if !supports_table_sources(host) || table.common.locked {
        return Err(EditDocumentError::UnsupportedContent);
    }
    let (index, cell) = caret_cell(table, target.row, target.column)?;
    if !supports_cell_source(cell) {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok((index, cell.paragraphs.get(target.paragraph).ok_or(missing)?))
}

fn scalar_at(paragraph: &Paragraph, byte: usize) -> Result<usize, EditDocumentError> {
    Ok(paragraph.text.get(..byte).ok_or(EditDocumentError::InvalidRange)?.chars().count())
}

impl EngineDocument {
    /// The 각주/미주 marks of a cell paragraph: the byte the caret stands at in front of each and
    /// its kind.
    pub(crate) fn cell_notes(&self, target: CellParagraph) -> Vec<(usize, BodyNoteKind)> {
        let Ok((_, paragraph)) = cell_paragraph(&self.core, target) else { return Vec::new() };
        note_marks(paragraph).into_iter()
            .map(|(scalar, _, kind)| (paragraph.text.char_indices().nth(scalar).map_or(paragraph.text.len(), |(byte, _)| byte), kind))
            .collect()
    }

    /// 입력 > 주석 > 각주 (Ctrl+N,N) at the cell caret `at`, as one edit: a new footnote as the
    /// body's, numbered among the document's footnotes. A place that already holds a mark, or a
    /// cell paragraph the caret does not take, is refused. Gives the caret, in front of the mark.
    pub(crate) fn add_cell_footnote(&mut self, at: CellTextPosition) -> Result<CellTextPosition, EditDocumentError> {
        let target = at.paragraph;
        let (index, paragraph) = cell_paragraph(&self.core, target)?;
        super::resolve_typing_cell_paragraph(&self.core, target)?;
        let scalar = scalar_at(paragraph, at.byte)?;
        if paragraph.controls.iter().zip(paragraph.control_text_positions())
            .any(|(control, position)| position == scalar && (control.is_logical_inline() || matches!(control, Control::CharOverlap(_))))
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let (text, count) = (paragraph.text.clone(), note_marks(paragraph).len());
        let anchor = target.table.anchor;
        let control = target.table.control;
        self.atomic_edit(|core| {
            let failed = |_| EditDocumentError::EditFailed;
            core.insert_footnote_in_cell_native(anchor.section, anchor.paragraph, control, index, target.paragraph, scalar)
                .map_err(failed)?;
            let (_, paragraph) = cell_paragraph(core, target).map_err(|_| EditDocumentError::EditFailed)?;
            let marks = note_marks(paragraph);
            let placed = paragraph.text == text && marks.len() == count + 1
                && marks.iter().any(|&(position, _, kind)| position == scalar && kind == BodyNoteKind::Footnote);
            placed.then_some(at).ok_or(EditDocumentError::EditFailed)
        })
    }

    /// Takes away, with what it holds, the 각주/미주 whose mark stands right after the cell caret
    /// `at` (Delete in front of it), as one edit; the text stays and the notes are numbered again.
    pub(crate) fn delete_cell_note(&mut self, at: CellTextPosition) -> Result<(), EditDocumentError> {
        let target = at.paragraph;
        let (index, paragraph) = cell_paragraph(&self.core, target)?;
        let scalar = scalar_at(paragraph, at.byte)?;
        let (_, control, _) = note_marks(paragraph).into_iter().find(|&(position, _, _)| position == scalar)
            .ok_or(EditDocumentError::InvalidRange)?;
        let (text, count) = (paragraph.text.clone(), paragraph.controls.len());
        let anchor = target.table.anchor;
        let table = target.table.control;
        self.atomic_edit(|core| {
            let failed = |_| EditDocumentError::EditFailed;
            core.delete_note_in_cell_native(anchor.section, anchor.paragraph, table, index, target.paragraph, control)
                .map_err(failed)?;
            let (_, paragraph) = cell_paragraph(core, target).map_err(|_| EditDocumentError::EditFailed)?;
            (paragraph.text == text && paragraph.controls.len() + 1 == count).then_some(()).ok_or(EditDocumentError::EditFailed)
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{new_document, open_document, BodyNoteKind, BodyParagraph, CellParagraph, CellTextPosition, CellTextRange,
        DocumentFormat, NewDocument, PageLength, PageRange, TextPosition};

    /// A 2×2 table whose first cell is merged through `end` ((0, 0) for none), holding `가나`.
    fn table(end: (u16, u16)) -> (crate::Document, CellParagraph) {
        let mut document = new_document(NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        let table = document.insert_table_with_width(TextPosition { paragraph: body, byte: 0 }, 2, 2, PageLength(41954)).unwrap().table;
        if end != (0, 0) {
            document.merge_table_cells(table, (0, 0), end).unwrap();
        }
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        document.replace_cell_text(CellTextRange { paragraph: cell, bytes: 0..0 }, "가나").unwrap();
        (document, cell)
    }

    /// Hangul 2024 (12-17): a footnote goes into a plain cell, a cell merged over columns and one
    /// merged over rows at the caret; the caret stands on each side of its mark's text, text typed
    /// in front of the mark goes in front, the note is drawn and saved, and Delete in front of the
    /// mark takes it away.
    #[test]
    fn a_footnote_goes_into_a_plain_or_merged_cell_and_the_caret_works_around_it() {
        for (end, label) in [((0, 0), "plain"), ((0, 1), "columns"), ((1, 0), "rows")] {
            let (mut document, cell) = table(end);
            let at = |byte| CellTextPosition { paragraph: cell, byte };
            let ka = "가".len();
            assert_eq!(document.add_cell_footnote(at(ka)), Ok(at(ka)), "{label}");
            assert_eq!(document.cell_paragraph_text(cell), Ok("가나"), "{label}");
            assert_eq!(document.cell_notes(cell), [(ka, BodyNoteKind::Footnote)], "{label}");
            // A second footnote at the same place is refused, as the body refuses it.
            assert!(document.add_cell_footnote(at(ka)).is_err(), "{label}");
            // The caret is drawn at each text place, the mark between 가 and 나.
            let carets: Vec<_> = [0, ka, "가나".len()].into_iter().map(|byte| document.cell_caret_rect(at(byte)).unwrap()).collect();
            assert!(carets[0].x < carets[1].x && carets[1].x < carets[2].x, "{label}: {carets:?}");
            let page = &document.layout(PageRange(0..1)).unwrap().pages[0];
            let region = page.table_cells.iter().chain(&page.merged_cells)
                .find(|region| (region.row, region.column) == (0, 0)).unwrap().bounds;
            let hit = document.hit_test_cell(0, region.x + region.width - 2.0, carets[2].y + carets[2].height / 2.0).unwrap();
            assert_eq!(hit, Some(at("가나".len())), "{label}");
            let hit = document.hit_test_cell(0, carets[0].x + 1.0, carets[0].y + carets[0].height / 2.0).unwrap();
            assert_eq!(hit, Some(at(0)), "{label}");
            // The note is drawn on the page as a cell footnote numbered 1.
            let views = document.page_cell_footnote_views(0).unwrap();
            assert_eq!(views.iter().map(|view| (view.cell, view.number)).collect::<Vec<_>>(), [(cell, 1)], "{label}");
            // Text typed in front of the mark goes in front of it (Hangul: 가X[각주]나).
            let typed = document.replace_cell_text(CellTextRange { paragraph: cell, bytes: ka..ka }, "X").unwrap();
            assert_eq!(typed.caret, at(ka + 1), "{label}");
            assert_eq!(document.cell_paragraph_text(cell), Ok("가X나"), "{label}");
            assert_eq!(document.cell_notes(cell), [(ka + 1, BodyNoteKind::Footnote)], "{label}");
            // Enter is not taken in a cell holding a mark yet, and leaves the cell as it was.
            assert_eq!(document.split_cell_paragraph(at("가X나".len()), false), Err(crate::EditDocumentError::UnsupportedContent), "{label}");
            assert_eq!(document.cell_paragraph_text(cell), Ok("가X나"), "{label}");
            assert_eq!(document.cell_notes(cell), [(ka + 1, BodyNoteKind::Footnote)], "{label}");
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let opened = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(opened.cell_paragraph_text(cell), Ok("가X나"), "{label} {format:?}");
                assert_eq!(opened.cell_notes(cell), [(ka + 1, BodyNoteKind::Footnote)], "{label} {format:?}");
                assert!(opened.cell_caret_rect(at("가X나".len())).is_ok(), "{label} {format:?}");
            }
            // Delete in front of the mark takes the note away.
            document.delete_cell_note(at(ka + 1)).unwrap();
            assert_eq!(document.cell_paragraph_text(cell), Ok("가X나"), "{label}");
            assert!(document.cell_notes(cell).is_empty(), "{label}");
            assert!(document.delete_cell_note(at(ka + 1)).is_err(), "{label}");
        }
    }

    /// Footnotes in cells are numbered in the document's order, whichever went in first.
    #[test]
    fn cell_footnotes_are_numbered_in_document_order() {
        let (mut document, cell) = table((0, 1));
        let below = CellParagraph { row: 1, ..cell };
        document.replace_cell_text(CellTextRange { paragraph: below, bytes: 0..0 }, "아래").unwrap();
        document.add_cell_footnote(CellTextPosition { paragraph: below, byte: "아래".len() }).unwrap();
        document.add_cell_footnote(CellTextPosition { paragraph: cell, byte: "가나".len() }).unwrap();
        let views = document.page_cell_footnote_views(0).unwrap();
        let mut numbers: Vec<_> = views.iter().map(|view| (view.cell.row, view.number)).collect();
        numbers.sort_unstable();
        assert_eq!(numbers, [(0, 1), (1, 2)]);
    }
}
