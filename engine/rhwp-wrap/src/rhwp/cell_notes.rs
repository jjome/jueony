//! 각주/미주 in table cells and merged cells, as Hangul 2024 puts them there (12-17, a private
//! COM instance running `InsertFootnote`/`InsertEndnote` with the caret in a 2×2 table's cell, in
//! a cell merged over two columns and in one merged over two rows): the note goes in at the caret
//! as a mark in the cell paragraph, numbered among the document's notes of its kind, and the caret
//! walks 0, 1, 9, 10 over `가[각주]나` there as in the body. Text typed in front of the mark goes
//! in front of it and text typed after it goes after it, and Backspace right after it asks
//! "지우기" before taking the note away.
//!
//! The wrapper gives the mark's two caret places ([`EngineDocument::cell_note_caret_sides`]) and
//! types after it; the engine puts notes in and takes them out (patches `-zzzc`, `-zzzq`).

use ::rhwp::model::control::Control;
use ::rhwp::model::paragraph::Paragraph;

use super::{body_paragraph, body_table, caret_cell, replacement_source, EngineDocument};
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

/// The control indices of the 각주/미주 marks a block from text scalar `first` to `last` holds:
/// a mark at the block's start (the caret in front of it) is in it, one at its end is not.
pub(super) fn marks_in_block(paragraph: &Paragraph, first: usize, last: usize) -> Vec<usize> {
    if first >= last {
        return Vec::new();
    }
    note_marks(paragraph).into_iter()
        .filter(|&(position, _, _)| first <= position && position < last)
        .map(|(_, index, _)| index)
        .collect()
}

/// The 각주/미주 marks of `paragraph`: (text scalar, control index).
pub(super) fn note_controls(paragraph: &Paragraph) -> Vec<(usize, usize)> {
    note_marks(paragraph).into_iter().map(|(position, index, _)| (position, index)).collect()
}

/// The editable cell paragraph `target` names and its cell index (a merged cell by its first row
/// and column).
pub(super) fn cell_paragraph(core: &::rhwp::DocumentCore, target: CellParagraph) -> Result<(usize, &Paragraph), EditDocumentError> {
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

    /// 입력 > 주석 > 각주 (Ctrl+N,N) or 미주 (Ctrl+N,E) at the cell caret `at`, as one edit: a new
    /// note as the body's, numbered among the document's notes of its kind. A place that already
    /// holds a mark, or a cell paragraph the caret does not take, is refused. Gives the caret, in
    /// front of the mark.
    pub(crate) fn add_cell_note(&mut self, at: CellTextPosition, kind: BodyNoteKind) -> Result<CellTextPosition, EditDocumentError> {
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
            match kind {
                BodyNoteKind::Footnote => core.insert_footnote_in_cell_native(anchor.section, anchor.paragraph, control, index, target.paragraph, scalar),
                BodyNoteKind::Endnote => core.insert_endnote_in_cell_native(anchor.section, anchor.paragraph, control, index, target.paragraph, scalar),
            }.map_err(failed)?;
            let (_, paragraph) = cell_paragraph(core, target).map_err(|_| EditDocumentError::EditFailed)?;
            let marks = note_marks(paragraph);
            let placed = paragraph.text == text && marks.len() == count + 1
                && marks.iter().any(|&(position, _, placed)| position == scalar && placed == kind);
            placed.then_some(at).ok_or(EditDocumentError::EditFailed)
        })
    }

    /// Text typed at the cell caret `at` on the back side of the 각주/미주 mark standing there goes
    /// after the mark (Hangul 2024, 12-17: Y typed right after the mark in `가[각주]나` gives
    /// `가[각주]Y나`), as one edit. Gives the caret after the text.
    pub(crate) fn type_after_cell_note(&mut self, at: CellTextPosition, text: &str) -> Result<CellTextPosition, EditDocumentError> {
        let target = at.paragraph;
        let (index, paragraph) = cell_paragraph(&self.core, target)?;
        super::resolve_typing_cell_paragraph(&self.core, target)?;
        let scalar = scalar_at(paragraph, at.byte)?;
        if text.is_empty() || text.chars().any(char::is_control) {
            return Err(EditDocumentError::InvalidRange);
        }
        let held = note_marks(paragraph).iter().filter(|&&(position, _, _)| position == scalar).count();
        if held == 0 {
            return Err(EditDocumentError::InvalidRange);
        }
        let mut expected = paragraph.text.clone();
        expected.insert_str(at.byte, text);
        let anchor = target.table.anchor;
        let control = target.table.control;
        self.atomic_edit(|core| {
            core.insert_text_after_control_in_cell_native(anchor.section, anchor.paragraph, control, index, target.paragraph, scalar, text)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let (_, paragraph) = cell_paragraph(core, target).map_err(|_| EditDocumentError::EditFailed)?;
            let kept = note_marks(paragraph).iter().filter(|&&(position, _, _)| position == scalar).count();
            (paragraph.text == expected && kept == held).then_some(()).ok_or(EditDocumentError::EditFailed)
        })?;
        Ok(CellTextPosition { byte: at.byte + text.len(), ..at })
    }

    /// The cell caret's two places at the 각주/미주 mark standing at `at` (Hangul 2024, 12-17: the
    /// caret walks 0, 1, 9, 10 over `가[각주]나`, in front of the mark and after it): the left and
    /// right edges of the mark drawn on the caret's line. `None` when no mark stands there.
    pub(crate) fn cell_note_caret_sides(&self, at: CellTextPosition) -> Option<(crate::CaretRect, crate::CaretRect)> {
        use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};

        /// The mark box with an edge nearest the caret on its line.
        fn find(node: &RenderNode, caret: &crate::CaretRect, best: &mut Option<(f64, f64, f64)>) {
            if !node.visible || node.editor_only {
                return;
            }
            if let RenderNodeType::FootnoteMarker(_) = &node.node_type {
                let (top, bottom) = (node.bbox.y, node.bbox.y + node.bbox.height);
                let (left, right) = (node.bbox.x, node.bbox.x + node.bbox.width);
                if bottom >= caret.y && top <= caret.y + caret.height {
                    let distance = (left - caret.x).abs().min((right - caret.x).abs());
                    if distance <= 1.5 && best.is_none_or(|(_, _, nearest)| distance < nearest) {
                        *best = Some((left, right, distance));
                    }
                }
            }
            for child in &node.children {
                find(child, caret, best);
            }
        }

        if !self.cell_notes(at.paragraph).iter().any(|(byte, _)| *byte == at.byte) {
            return None;
        }
        let caret = self.cell_caret_rect(at).ok()?;
        let tree = self.core.build_page_render_tree(caret.page_index).ok()?;
        let mut best = None;
        find(&tree.root, &caret, &mut best);
        let (left, right, _) = best?;
        (right > left).then_some((crate::CaretRect { x: left, ..caret }, crate::CaretRect { x: right, ..caret }))
    }

    /// The first paragraph's text of the 각주/미주 whose mark stands at the cell caret `at`, as the
    /// note box shows it (the number is a control, not text).
    pub(crate) fn cell_note_text(&self, at: CellTextPosition) -> Result<String, EditDocumentError> {
        let (_, paragraph) = cell_paragraph(&self.core, at.paragraph)?;
        let scalar = scalar_at(paragraph, at.byte)?;
        let (_, control, _) = note_marks(paragraph).into_iter().find(|&(position, _, _)| position == scalar)
            .ok_or(EditDocumentError::InvalidRange)?;
        let first = match paragraph.controls.get(control) {
            Some(Control::Footnote(note)) => note.paragraphs.first(),
            Some(Control::Endnote(note)) => note.paragraphs.first(),
            _ => None,
        };
        first.map(|paragraph| paragraph.text.clone()).ok_or(EditDocumentError::UnsupportedContent)
    }

    /// Replaces `bytes` of the first paragraph's text of the 각주/미주 whose mark stands at the cell
    /// caret `at` with `replacement`, as one edit (Hangul 2024, 12-17/12-18: a note put in a cell
    /// takes the caret inside it to be typed). The cell text and its marks stay.
    pub(crate) fn replace_cell_note_text(
        &mut self, at: CellTextPosition, bytes: std::ops::Range<usize>, replacement: &str,
    ) -> Result<(), EditDocumentError> {
        let target = at.paragraph;
        let (index, paragraph) = cell_paragraph(&self.core, target)?;
        let scalar = scalar_at(paragraph, at.byte)?;
        let (_, control, _) = note_marks(paragraph).into_iter().find(|&(position, _, _)| position == scalar)
            .ok_or(EditDocumentError::InvalidRange)?;
        let original = self.cell_note_text(at)?;
        if replacement.chars().any(char::is_control) {
            return Err(EditDocumentError::InvalidRange);
        }
        let (before, selected) = replacement_source(&original, &bytes, replacement)?;
        if selected == replacement {
            return Ok(());
        }
        let (offset, count) = (before.chars().count(), selected.chars().count());
        let mut expected = original.clone();
        expected.replace_range(bytes, replacement);
        let (text, controls) = (paragraph.text.clone(), paragraph.controls.len());
        let anchor = target.table.anchor;
        let table = target.table.control;
        self.atomic_edit(|core| {
            core.replace_text_in_cell_note_native(anchor.section, anchor.paragraph, table, index, target.paragraph, control, 0, offset, count, replacement)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let (_, paragraph) = cell_paragraph(core, target).map_err(|_| EditDocumentError::EditFailed)?;
            let written = match paragraph.controls.get(control) {
                Some(Control::Footnote(note)) => note.paragraphs.first().map(|first| first.text.as_str()),
                Some(Control::Endnote(note)) => note.paragraphs.first().map(|first| first.text.as_str()),
                _ => None,
            };
            (paragraph.text == text && paragraph.controls.len() == controls && written == Some(expected.as_str()))
                .then_some(()).ok_or(EditDocumentError::EditFailed)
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

    /// The 각주/미주 marks drawn on page 0, top to bottom then left to right: (y, x, number).
    fn drawn_marks(document: &crate::Document) -> Vec<u16> {
        use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
        fn walk(node: &RenderNode, out: &mut Vec<(f64, f64, u16)>) {
            if let RenderNodeType::FootnoteMarker(marker) = &node.node_type {
                out.push((node.bbox.y, node.bbox.x, marker.number));
            }
            for child in &node.children {
                walk(child, out);
            }
        }
        let tree = document.inner.core.build_page_render_tree(0).unwrap();
        let mut marks = Vec::new();
        walk(&tree.root, &mut marks);
        marks.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        marks.into_iter().map(|(_, _, number)| number).collect()
    }

    /// Hangul 2024 (12-17): `InsertEndnote` puts an endnote in a plain cell, a cell merged over
    /// columns and one merged over rows, numbered among the document's endnotes (one in the body
    /// before the table made the cell's 2); the caret walks 0, 1, 9, 10 over its mark as over a
    /// footnote's. Jueony puts it there, numbers and draws it, saves it in HWP and HWPX, and gives
    /// the caret both places at the mark.
    #[test]
    fn an_endnote_goes_into_a_plain_or_merged_cell_numbered_in_document_order() {
        for (end, label) in [((0, 0), "plain"), ((0, 1), "columns"), ((1, 0), "rows")] {
            let (mut document, cell) = table(end);
            let at = |byte| CellTextPosition { paragraph: cell, byte };
            let (ka, na) = ("가".len(), "가나".len());
            assert_eq!(document.add_cell_note(at(na), BodyNoteKind::Endnote), Ok(at(na)), "{label}");
            assert_eq!(document.cell_paragraph_text(cell), Ok("가나"), "{label}");
            assert_eq!(document.cell_notes(cell), [(na, BodyNoteKind::Endnote)], "{label}");
            assert!(document.add_cell_note(at(na), BodyNoteKind::Footnote).is_err(), "{label}: a second mark at the same place");
            // A second endnote earlier in the cell takes number 1 and moves the first to 2.
            assert_eq!(document.add_cell_note(at(ka), BodyNoteKind::Endnote), Ok(at(ka)), "{label}");
            assert_eq!(drawn_marks(&document), [1, 2], "{label}");
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let opened = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(opened.cell_paragraph_text(cell), Ok("가나"), "{label} {format:?}");
                assert_eq!(opened.cell_notes(cell), [(ka, BodyNoteKind::Endnote), (na, BodyNoteKind::Endnote)], "{label} {format:?}");
                assert_eq!(drawn_marks(&opened), [1, 2], "{label} {format:?}");
            }
            let (before, after) = document.cell_note_caret_sides(at(ka)).expect("two caret places");
            assert!(before.x < after.x, "{label}: {before:?} {after:?}");
            document.delete_cell_note(at(ka)).unwrap();
            assert_eq!(drawn_marks(&document), [1], "{label}");
        }
    }

    /// The caret has a place on each side of a cell's note mark (Hangul 2024 walks 0, 1, 9, 10 over
    /// `가[각주]나`, 12-17): the place in front of the mark is where the engine draws the caret,
    /// the one after it right of the mark, and text typed after the mark goes after it (Hangul:
    /// `가[각주]Y나`).
    #[test]
    fn the_cell_caret_has_a_place_on_each_side_of_a_note_mark() {
        let (mut document, cell) = table((0, 0));
        let at = |byte| CellTextPosition { paragraph: cell, byte };
        let ka = "가".len();
        assert_eq!(document.cell_note_caret_sides(at(ka)), None, "no mark yet");
        document.add_cell_footnote(at(ka)).unwrap();
        let drawn = document.cell_caret_rect(at(ka)).unwrap();
        let (before, after) = document.cell_note_caret_sides(at(ka)).expect("two caret places");
        assert!((before.x - drawn.x).abs() < 0.5, "{before:?} {drawn:?}");
        assert!(after.x > before.x && after.x < document.cell_caret_rect(at("가나".len())).unwrap().x, "{before:?} {after:?}");
        assert_eq!((before.y, after.y, before.page_index), (drawn.y, drawn.y, drawn.page_index));
        assert_eq!(document.cell_note_caret_sides(at(0)), None);
        assert_eq!(document.type_after_cell_note(at(ka), "Y"), Ok(at(ka + 1)));
        assert_eq!(document.cell_paragraph_text(cell), Ok("가Y나"));
        assert_eq!(document.cell_notes(cell), [(ka, BodyNoteKind::Footnote)]);
        assert!(document.type_after_cell_note(at(0), "Z").is_err(), "no mark there");
        let typed = document.replace_cell_text(CellTextRange { paragraph: cell, bytes: ka..ka }, "X").unwrap();
        assert_eq!(typed.caret, at(ka + 1));
        assert_eq!(document.cell_paragraph_text(cell), Ok("가XY나"));
        assert_eq!(document.cell_notes(cell), [(ka + 1, BodyNoteKind::Footnote)]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let opened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(opened.cell_notes(cell), [(ka + 1, BodyNoteKind::Footnote)], "{format:?}");
        }
    }

    /// Hangul 2024 (12-17): Enter in front of a cell's footnote mark in `가[각주]나` gives `가` and
    /// `[각주]나` with the caret in front of the mark, and Enter after it gives `가[각주]` and `나`.
    /// BackSpace at the new paragraph's start joins them again with the mark kept.
    #[test]
    fn enter_at_a_cell_note_mark_splits_the_paragraph_on_the_caret_side() {
        for (end, label) in [((0, 0), "plain"), ((1, 0), "rows")] {
            for after in [false, true] {
                let (mut document, cell) = table(end);
                let at = |paragraph, byte| CellTextPosition { paragraph: CellParagraph { paragraph, ..cell }, byte };
                let ka = "가".len();
                document.add_cell_footnote(at(0, ka)).unwrap();
                assert_eq!(document.split_cell_paragraph(at(0, ka), after), Ok(at(1, 0)), "{label} {after}");
                let next = CellParagraph { paragraph: 1, ..cell };
                assert_eq!((document.cell_paragraph_text(cell), document.cell_paragraph_text(next)), (Ok("가"), Ok("나")), "{label} {after}");
                let (kept, carried) = if after { (vec![(ka, BodyNoteKind::Footnote)], vec![]) } else { (vec![], vec![(0, BodyNoteKind::Footnote)]) };
                assert_eq!((document.cell_notes(cell), document.cell_notes(next)), (kept.clone(), carried.clone()), "{label} {after}");
                assert_eq!(document.page_cell_footnote_views(0).unwrap().len(), 1, "{label} {after}");
                // The mark keeps its two caret places where it went.
                let mark = if after { at(0, ka) } else { at(1, 0) };
                assert!(document.cell_note_caret_sides(mark).is_some(), "{label} {after}");
                for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                    let opened = open_document(&document.encode(format).unwrap()).unwrap();
                    assert_eq!((opened.cell_notes(cell), opened.cell_notes(next)), (kept.clone(), carried.clone()), "{label} {after} {format:?}");
                }
                // Typing goes on in both paragraphs, and Enter at the end of the second one too.
                document.replace_cell_text(CellTextRange { paragraph: next, bytes: "나".len().."나".len() }, "다").unwrap();
                assert_eq!(document.split_cell_paragraph(at(1, "나다".len()), false), Ok(at(2, 0)), "{label} {after}");
                // BackSpace at the second paragraph's start joins it back, the mark kept.
                document.replace_cell_span(at(0, ka), at(1, 0), "").unwrap();
                assert_eq!(document.cell_paragraph_text(cell), Ok("가나다"), "{label} {after}");
                assert_eq!(document.cell_notes(cell), [(ka, BodyNoteKind::Footnote)], "{label} {after}");
                // A block over the mark takes the note away with its text (Hangul 2024, 12-18).
                assert!(document.replace_cell_span(at(0, 0), at(1, 0), "").is_ok(), "{label} {after}");
                assert_eq!(document.cell_paragraph_text(cell), Ok(""), "{label} {after}");
                assert!(document.cell_notes(cell).is_empty(), "{label} {after}");
                assert!(drawn_marks(&document).is_empty(), "{label} {after}");
            }
        }
    }

    /// Hangul 2024 (12-18): Delete, BackSpace or typing over a block of a cell holding a footnote
    /// mark takes the note away with the text and asks nothing, over one paragraph or two; a block
    /// that ends in front of the mark leaves it.
    #[test]
    fn a_block_holding_a_cell_note_mark_takes_the_note_away() {
        let (mut document, cell) = table((0, 0));
        let at = |paragraph, byte| CellTextPosition { paragraph: CellParagraph { paragraph, ..cell }, byte };
        let ka = "가".len();
        document.add_cell_footnote(at(0, ka)).unwrap();
        // A block ending in front of the mark leaves it.
        document.replace_cell_text(CellTextRange { paragraph: cell, bytes: 0..ka }, "").unwrap();
        assert_eq!(document.cell_paragraph_text(cell), Ok("나"));
        assert_eq!(document.cell_notes(cell), [(0, BodyNoteKind::Footnote)]);
        // Typing over a block holding it replaces the text and takes the note.
        let typed = document.replace_cell_text(CellTextRange { paragraph: cell, bytes: 0.."나".len() }, "X").unwrap();
        assert_eq!(typed.caret, at(0, 1));
        assert_eq!(document.cell_paragraph_text(cell), Ok("X"));
        assert!(document.cell_notes(cell).is_empty());
        // Two footnotes, one in each paragraph, go with a block over both paragraphs; the second
        // cell's footnote, now the only one, is numbered 1.
        let (mut document, cell) = table((0, 0));
        let below = CellParagraph { row: 1, ..cell };
        document.replace_cell_text(CellTextRange { paragraph: below, bytes: 0..0 }, "아래").unwrap();
        document.add_cell_footnote(CellTextPosition { paragraph: below, byte: "아래".len() }).unwrap();
        document.add_cell_footnote(at(0, ka)).unwrap();
        let next = document.split_cell_paragraph(at(0, "가나".len()), false).unwrap();
        document.replace_cell_text(CellTextRange { paragraph: next.paragraph, bytes: 0..0 }, "다").unwrap();
        document.add_cell_footnote(at(1, 0)).unwrap();
        assert_eq!(drawn_marks(&document), [1, 2, 3]);
        document.replace_cell_span(at(0, ka), at(1, "다".len()), "").unwrap();
        assert_eq!(document.cell_paragraph_text(cell), Ok("가"));
        assert!(document.cell_notes(cell).is_empty());
        assert_eq!(drawn_marks(&document), [1]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let opened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(opened.cell_paragraph_text(cell), Ok("가"), "{format:?}");
            assert!(opened.cell_notes(cell).is_empty(), "{format:?}");
        }
    }

    /// A note put at the very start of a cell's text, and in an empty cell, is drawn and read as
    /// Hangul 2024 puts them there (12-18: `InsertFootnote` at a cell's start and in an empty cell).
    #[test]
    fn a_note_at_the_start_of_a_cell_or_in_an_empty_cell_is_drawn() {
        let (mut document, cell) = table((0, 0));
        let empty = CellParagraph { column: 1, ..cell };
        document.add_cell_footnote(CellTextPosition { paragraph: cell, byte: 0 }).unwrap();
        document.add_cell_footnote(CellTextPosition { paragraph: empty, byte: 0 }).unwrap();
        assert_eq!(document.cell_notes(cell), [(0, BodyNoteKind::Footnote)]);
        assert_eq!(document.cell_notes(empty), [(0, BodyNoteKind::Footnote)]);
        assert_eq!(drawn_marks(&document), [1, 2]);
        let mut views: Vec<_> = document.page_cell_footnote_views(0).unwrap().iter().map(|view| (view.cell, view.number)).collect();
        views.sort_by_key(|(_, number)| *number);
        assert_eq!(views, [(cell, 1), (empty, 2)]);
        for paragraph in [cell, empty] {
            assert!(document.cell_note_caret_sides(CellTextPosition { paragraph, byte: 0 }).is_some(), "{paragraph:?}");
        }
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let opened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(drawn_marks(&opened), [1, 2], "{format:?}");
        }
    }

    /// The text of a note put in a cell is typed into it (Hangul 2024 takes the caret into the new
    /// note, 12-17/12-18): the note's first paragraph takes the text, drawn and saved, and the cell
    /// text stays.
    #[test]
    fn a_cell_note_takes_its_text() {
        for kind in [BodyNoteKind::Footnote, BodyNoteKind::Endnote] {
            let (mut document, cell) = table((0, 1));
            let at = CellTextPosition { paragraph: cell, byte: "가".len() };
            document.add_cell_note(at, kind).unwrap();
            let original = document.cell_note_text(at).unwrap();
            let end = original.len();
            document.replace_cell_note_text(at, end..end, "주석 글").unwrap();
            assert_eq!(document.cell_note_text(at).unwrap(), format!("{original}주석 글"), "{kind:?}");
            assert_eq!(document.cell_paragraph_text(cell), Ok("가나"), "{kind:?}");
            assert_eq!(document.cell_notes(cell), [("가".len(), kind)], "{kind:?}");
            if kind == BodyNoteKind::Footnote {
                let views = document.page_cell_footnote_views(0).unwrap();
                assert!(views.iter().any(|view| view.text.contains("주석 글")), "{views:?}");
            }
            // Text that is no longer there is replaced, and nothing changes for the same text.
            document.replace_cell_note_text(at, end..end + "주석".len(), "메모").unwrap();
            assert_eq!(document.cell_note_text(at).unwrap(), format!("{original}메모 글"), "{kind:?}");
            assert!(document.replace_cell_note_text(at, 0..original.len() + 100, "").is_err(), "{kind:?}");
            assert!(document.cell_note_text(CellTextPosition { byte: 0, ..at }).is_err(), "{kind:?}: no mark there");
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let opened = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(opened.cell_note_text(at).unwrap(), format!("{original}메모 글"), "{kind:?} {format:?}");
            }
        }
    }
}
