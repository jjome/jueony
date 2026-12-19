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
use crate::{BodyNoteKind, BodyParagraph, CellParagraph, CellTextPosition, EditDocumentError, NestedCellAddress};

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
        if !self.cell_notes(at.paragraph).iter().any(|(byte, _)| *byte == at.byte) {
            return None;
        }
        let caret = self.cell_caret_rect(at).ok()?;
        self.note_mark_caret_sides(caret)
    }

    /// The caret's two places at the 각주/미주 mark drawn at `caret` (on its line, an edge within
    /// a pixel and a half of it): the mark's left and right edges.
    pub(crate) fn note_mark_caret_sides(&self, caret: crate::CaretRect) -> Option<(crate::CaretRect, crate::CaretRect)> {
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

    /// The 각주/미주 marks of a cell paragraph of a table inside a table cell: the byte the caret
    /// stands at in front of each and its kind.
    pub(crate) fn nested_cell_notes(&self, address: &NestedCellAddress) -> Vec<(usize, BodyNoteKind)> {
        let Ok((paragraph, _)) = super::nested_cell::resolve_with(&self.core, address, true) else { return Vec::new() };
        note_marks(paragraph).into_iter().map(|(scalar, _, kind)| (byte_of(paragraph, scalar), kind)).collect()
    }

    /// 입력 > 주석 > 각주 (Ctrl+N,N) or 미주 (Ctrl+N,E) at byte `at` of a cell paragraph of a table
    /// inside a table cell, as one edit (Hangul 2024, 12-18: `InsertFootnote` there puts the note in
    /// that inner cell paragraph and takes the caret into it). Gives the caret byte, in front of the
    /// mark.
    pub(crate) fn add_nested_cell_note(
        &mut self, address: &NestedCellAddress, at: usize, kind: BodyNoteKind,
    ) -> Result<usize, EditDocumentError> {
        self.add_nested_cell_note_beside(address, at, kind, true)
    }

    /// [`Self::add_nested_cell_note`] with the caret on the back (`after_overlap`) or front side of
    /// a 글자 겹치기 standing at `at`: Hangul 2024 (12-19, a private COM instance over `가[겹]나` in
    /// a nested cell) puts the note after the 글자 겹치기 from its back side and in front of it from
    /// its front side; a paragraph holding one takes notes anywhere else too.
    pub(crate) fn add_nested_cell_note_beside(
        &mut self, address: &NestedCellAddress, at: usize, kind: BodyNoteKind, after_overlap: bool,
    ) -> Result<usize, EditDocumentError> {
        let (paragraph, path) = super::nested_cell::resolve_with(&self.core, address, true)?;
        let scalar = scalar_at(paragraph, at)?;
        if paragraph.controls.iter().zip(paragraph.control_text_positions())
            .any(|(control, position)| position == scalar && control.is_logical_inline())
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let front = !after_overlap && paragraph.controls.iter().zip(paragraph.control_text_positions())
            .any(|(control, position)| position == scalar && matches!(control, Control::CharOverlap(_)));
        let (text, count) = (paragraph.text.clone(), note_marks(paragraph).len());
        let BodyParagraph { section, paragraph: parent } = address.anchor;
        self.atomic_edit(|core| {
            core.insert_note_in_cell_by_path_side_native(section, parent, &path, scalar, kind == BodyNoteKind::Endnote, front)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let (paragraph, _) = super::nested_cell::resolve_with(core, address, true).map_err(|_| EditDocumentError::EditFailed)?;
            let marks = note_marks(paragraph);
            let placed = paragraph.text == text && marks.len() == count + 1
                && marks.iter().any(|&(position, _, placed)| position == scalar && placed == kind);
            placed.then_some(at).ok_or(EditDocumentError::EditFailed)
        })
    }

    /// Text typed at byte `at` of a nested cell paragraph with the caret on the back side of the
    /// 각주/미주 mark standing there goes after the mark, as in a table cell, as one edit. Gives the
    /// caret byte after the text.
    pub(crate) fn type_after_nested_cell_note(
        &mut self, address: &NestedCellAddress, at: usize, text: &str,
    ) -> Result<usize, EditDocumentError> {
        let (paragraph, path) = super::nested_cell::resolve_with(&self.core, address, true)?;
        let scalar = scalar_at(paragraph, at)?;
        if text.is_empty() || text.chars().any(char::is_control) {
            return Err(EditDocumentError::InvalidRange);
        }
        let held = note_marks(paragraph).iter().filter(|&&(position, _, _)| position == scalar).count();
        if held == 0 {
            return Err(EditDocumentError::InvalidRange);
        }
        let mut expected = paragraph.text.clone();
        expected.insert_str(at, text);
        let BodyParagraph { section, paragraph: parent } = address.anchor;
        self.atomic_edit(|core| {
            core.insert_text_after_control_in_cell_by_path(section, parent, &path, scalar, text)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let (paragraph, _) = super::nested_cell::resolve_with(core, address, true).map_err(|_| EditDocumentError::EditFailed)?;
            let kept = note_marks(paragraph).iter().filter(|&&(position, _, _)| position == scalar).count();
            (paragraph.text == expected && kept == held).then_some(at + text.len()).ok_or(EditDocumentError::EditFailed)
        })
    }

    /// The first paragraph's text of the 각주/미주 whose mark stands at byte `at` of a nested cell
    /// paragraph, as the note box shows it.
    pub(crate) fn nested_cell_note_text(&self, address: &NestedCellAddress, at: usize) -> Result<String, EditDocumentError> {
        let (paragraph, _) = super::nested_cell::resolve_with(&self.core, address, true)?;
        let control = note_control_at(paragraph, at)?;
        first_note_paragraph(paragraph, control).map(|first| first.text.clone()).ok_or(EditDocumentError::UnsupportedContent)
    }

    /// Replaces `bytes` of the first paragraph's text of the 각주/미주 whose mark stands at byte
    /// `at` of a nested cell paragraph with `replacement`, as one edit; the cell text stays.
    pub(crate) fn replace_nested_cell_note_text(
        &mut self, address: &NestedCellAddress, at: usize, bytes: std::ops::Range<usize>, replacement: &str,
    ) -> Result<(), EditDocumentError> {
        let original = self.nested_cell_note_text(address, at)?;
        let (paragraph, path) = super::nested_cell::resolve_with(&self.core, address, true)?;
        let control = note_control_at(paragraph, at)?;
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
        let BodyParagraph { section, paragraph: parent } = address.anchor;
        self.atomic_edit(|core| {
            core.replace_text_in_cell_note_by_path_native(section, parent, &path, control, 0, offset, count, replacement)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let (paragraph, _) = super::nested_cell::resolve_with(core, address, true).map_err(|_| EditDocumentError::EditFailed)?;
            let written = first_note_paragraph(paragraph, control).map(|first| first.text.as_str());
            (paragraph.text == text && paragraph.controls.len() == controls && written == Some(expected.as_str()))
                .then_some(()).ok_or(EditDocumentError::EditFailed)
        })
    }

    /// Takes away, with what it holds, the 각주/미주 whose mark stands at byte `at` of a nested
    /// cell paragraph (Delete in front of it, BackSpace after it), as one edit; the text stays and
    /// the notes are numbered again.
    pub(crate) fn delete_nested_cell_note(&mut self, address: &NestedCellAddress, at: usize) -> Result<(), EditDocumentError> {
        let (paragraph, path) = super::nested_cell::resolve_with(&self.core, address, true)?;
        let control = note_control_at(paragraph, at)?;
        let (text, count) = (paragraph.text.clone(), paragraph.controls.len());
        let BodyParagraph { section, paragraph: parent } = address.anchor;
        self.atomic_edit(|core| {
            core.delete_note_in_cell_by_path_native(section, parent, &path, control)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let (paragraph, _) = super::nested_cell::resolve_with(core, address, true).map_err(|_| EditDocumentError::EditFailed)?;
            (paragraph.text == text && paragraph.controls.len() + 1 == count).then_some(()).ok_or(EditDocumentError::EditFailed)
        })
    }
}

impl EngineDocument {
    /// Enter at byte `at` of a nested cell paragraph whose controls, if any, are 각주/미주 marks,
    /// 글자 겹치기 or 숨은 설명: the paragraph splits there and a mark (or 글자 겹치기) at the caret
    /// goes into the new paragraph from its front side and stays from its back side
    /// (`after_mark`), as in a table cell (Hangul 2024, 12-17); a 숨은 설명 there stays, the caret
    /// standing after it. Gives the new paragraph's address; the caret goes to its start.
    pub(crate) fn split_nested_cell_paragraph(
        &mut self, address: &NestedCellAddress, at: usize, after_mark: bool,
    ) -> Result<NestedCellAddress, EditDocumentError> {
        self.split_nested_cell_paragraph_over(address, at..at, after_mark)
    }

    /// Enter over the block `bytes` of a nested cell paragraph (empty for none), as Hangul 2024
    /// types a paragraph break over a block: the block goes — a 각주/미주 mark at its start with
    /// it, unless the block was begun on the mark's back side (`after_mark`, 12-18) — and the
    /// paragraph splits where it began, as one edit.
    pub(crate) fn split_nested_cell_paragraph_over(
        &mut self, address: &NestedCellAddress, bytes: std::ops::Range<usize>, after_mark: bool,
    ) -> Result<NestedCellAddress, EditDocumentError> {
        let (paragraph, _) = super::nested_cell::resolve_with(&self.core, address, true)?;
        if !splits_in_nested_cell(paragraph) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        paragraph.text.get(bytes.clone()).ok_or(EditDocumentError::InvalidRange)?;
        let mut next = address.clone();
        let last = next.path.last_mut().ok_or(EditDocumentError::InvalidRange)?;
        last.paragraph += 1;
        let at = bytes.start;
        self.atomic_edit(|core| {
            if !bytes.is_empty() {
                super::nested_cell::type_nested_in(core, address, bytes, "", !after_mark)?;
            }
            let (paragraph, path) = super::nested_cell::resolve_with(core, address, true)?;
            let scalar = scalar_at(paragraph, at)?;
            let stays = |(position, control): (usize, &Control)| position < scalar
                || (position == scalar && (after_mark || matches!(control, Control::HiddenComment(_))));
            let positions = paragraph.control_text_positions();
            let total = paragraph.controls.len();
            let kept = positions.iter().copied().zip(&paragraph.controls).filter(|&item| stays(item)).count();
            let (head, tail) = (paragraph.text[..at].to_owned(), paragraph.text[at..].to_owned());
            let logical = scalar + kept;
            let BodyParagraph { section, paragraph: parent } = address.anchor;
            core.split_paragraph_in_cell_by_path(section, parent, &path, logical, None)
                .map_err(|_| EditDocumentError::EditFailed)?;
            let (first, _) = super::nested_cell::resolve_with(core, address, true).map_err(|_| EditDocumentError::EditFailed)?;
            let (second, _) = super::nested_cell::resolve_with(core, &next, true).map_err(|_| EditDocumentError::EditFailed)?;
            let fits = first.text == head && second.text == tail
                && first.controls.len() == kept && second.controls.len() == total - kept;
            fits.then(|| next.clone()).ok_or(EditDocumentError::EditFailed)
        })
    }
}

/// A nested cell paragraph Enter splits: plain, or holding only 각주/미주 marks, 글자 겹치기 and
/// 숨은 설명 (12-18; other controls are refused).
fn splits_in_nested_cell(paragraph: &Paragraph) -> bool {
    paragraph.controls.iter().all(|control| matches!(control,
        Control::Footnote(_) | Control::Endnote(_) | Control::CharOverlap(_) | Control::HiddenComment(_)))
}

/// The byte of text scalar `scalar` of `paragraph` (its end past the last).
fn byte_of(paragraph: &Paragraph, scalar: usize) -> usize {
    paragraph.text.char_indices().nth(scalar).map_or(paragraph.text.len(), |(byte, _)| byte)
}

/// The control index of the 각주/미주 mark standing at byte `at` of `paragraph`.
fn note_control_at(paragraph: &Paragraph, at: usize) -> Result<usize, EditDocumentError> {
    let scalar = scalar_at(paragraph, at)?;
    note_marks(paragraph).into_iter().find(|&(position, _, _)| position == scalar)
        .map(|(_, control, _)| control).ok_or(EditDocumentError::InvalidRange)
}

fn first_note_paragraph(paragraph: &Paragraph, control: usize) -> Option<&Paragraph> {
    match paragraph.controls.get(control) {
        Some(Control::Footnote(note)) => note.paragraphs.first(),
        Some(Control::Endnote(note)) => note.paragraphs.first(),
        _ => None,
    }
}

/// A nested cell paragraph whose controls are 각주/미주 marks, with or without 글자 겹치기 and 숨은
/// 설명: the caret and typing take it as a table cell's (12-18).
pub(super) fn notes_and_marks(paragraph: &Paragraph) -> bool {
    paragraph.controls.iter().any(|control| matches!(control, Control::Footnote(_) | Control::Endnote(_)))
        && paragraph.controls.iter().all(|control| matches!(control,
            Control::Footnote(_) | Control::Endnote(_) | Control::CharOverlap(_) | Control::HiddenComment(_)))
        && paragraph.field_ranges.is_empty()
        && super::sources::supports_ruby_cell_paragraph(paragraph)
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

    fn sorted_marks(document: &crate::Document) -> Vec<u16> {
        let mut marks = drawn_marks(document);
        marks.sort_unstable();
        marks
    }

    /// A 1×2 table whose first cell holds a 2×2 table; its first cell holds `가나`.
    fn nested() -> (crate::Document, crate::NestedCellAddress, crate::CellViewPosition) {
        let mut document = new_document(NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        let table = document.insert_table_with_width(TextPosition { paragraph: body, byte: 0 }, 1, 2, PageLength(41954)).unwrap().table;
        let first = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let inner = document.insert_table_in_cell(CellTextPosition { paragraph: first, byte: 0 }, 2, 2).unwrap();
        let outer = inner.parent;
        let address = crate::NestedCellAddress { anchor: table.anchor, path: vec![
            crate::CellPathStep { control: table.control, row: outer.row, column: outer.column, paragraph: outer.paragraph },
            crate::CellPathStep { control: inner.control, row: 0, column: 0, paragraph: 0 },
        ] };
        document.type_nested_cell_text(&address, 0..0, "가나").unwrap();
        let owners = vec![crate::NestedTableOwner { row: outer.row, column: outer.column, paragraph: outer.paragraph, control: inner.control }];
        let view = crate::CellViewPosition { root: table, owners, row: 0, column: 0, paragraph: 0, byte: 0 };
        (document, address, view)
    }

    /// Hangul 2024 (12-18): `InsertFootnote` with the caret in a cell of a table inside a table
    /// cell puts the note in that inner cell paragraph. Jueony puts a footnote or endnote there,
    /// numbers it among the document's notes, draws its mark and the footnote at the page foot,
    /// gives the caret both places at the mark, types on both sides of it and into the note, keeps
    /// it through saving in HWP and HWPX, and takes it away.
    #[test]
    fn a_note_goes_into_a_nested_table_cell_like_a_table_cell() {
        for kind in [BodyNoteKind::Footnote, BodyNoteKind::Endnote] {
            let (mut document, address, view) = nested();
            let ka = "가".len();
            // A footnote in the outer table's second cell comes after it in document order.
            let second = CellParagraph { column: 1, ..CellParagraph { table: view.root, row: 0, column: 0, paragraph: 0 } };
            document.replace_cell_text(CellTextRange { paragraph: second, bytes: 0..0 }, "옆").unwrap();
            document.add_cell_note(CellTextPosition { paragraph: second, byte: "옆".len() }, kind).unwrap();
            assert_eq!(document.add_nested_cell_note(&address, ka, kind), Ok(ka), "{kind:?}");
            assert_eq!(document.nested_cell_notes(&address), [(ka, kind)], "{kind:?}");
            assert_eq!(document.nested_cell_text(&address), Ok("가나"), "{kind:?}");
            if kind == BodyNoteKind::Footnote {
                assert_eq!(sorted_marks(&document), [1, 2], "{kind:?}: the marks in both cells");
            }
            // The caret has a place on each side of the mark.
            let caret = document.view_cell_caret(&crate::CellViewPosition { byte: ka, ..view.clone() }).expect("the caret is drawn");
            let (before, after) = document.note_mark_caret_sides(caret).expect("the mark is drawn at the caret");
            assert!(after.x > before.x, "{kind:?}: {before:?} {after:?}");
            // Text typed in front of the mark goes in front, typed after it goes after.
            assert_eq!(document.type_nested_cell_text(&address, ka..ka, "X"), Ok(ka + 1), "{kind:?}");
            assert_eq!(document.nested_cell_notes(&address), [(ka + 1, kind)], "{kind:?}");
            assert_eq!(document.type_after_nested_cell_note(&address, ka + 1, "Y"), Ok(ka + 2), "{kind:?}");
            assert_eq!(document.nested_cell_text(&address), Ok("가XY나"), "{kind:?}");
            assert_eq!(document.nested_cell_notes(&address), [(ka + 1, kind)], "{kind:?}");
            assert!(document.type_after_nested_cell_note(&address, 0, "Z").is_err(), "{kind:?}: no mark there");
            // The character after the mark erased leaves the mark; BackSpace over the one before too.
            assert_eq!(document.type_nested_cell_text_after_marks(&address, ka + 1..ka + 2, ""), Ok(ka + 1), "{kind:?}");
            assert_eq!(document.type_nested_cell_text(&address, ka..ka + 1, ""), Ok(ka), "{kind:?}");
            assert_eq!(document.nested_cell_text(&address), Ok("가나"), "{kind:?}");
            assert_eq!(document.nested_cell_notes(&address), [(ka, kind)], "{kind:?}");
            // The note's text, drawn at the foot for a footnote.
            let original = document.nested_cell_note_text(&address, ka).unwrap();
            let end = original.len();
            document.replace_nested_cell_note_text(&address, ka, end..end, "안쪽 주석").unwrap();
            assert_eq!(document.nested_cell_note_text(&address, ka).unwrap(), format!("{original}안쪽 주석"), "{kind:?}");
            assert_eq!(document.nested_cell_text(&address), Ok("가나"), "{kind:?}");
            if kind == BodyNoteKind::Footnote {
                let layout = document.layout(PageRange(0..1)).unwrap();
                assert!(layout.pages[0].text.iter().any(|run| run.text.contains("안쪽")), "the footnote is drawn at the foot");
            }
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let opened = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(opened.nested_cell_notes(&address), [(ka, kind)], "{kind:?} {format:?}");
                assert_eq!(opened.nested_cell_text(&address), Ok("가나"), "{kind:?} {format:?}");
                assert_eq!(opened.nested_cell_note_text(&address, ka).unwrap(), format!("{original}안쪽 주석"), "{kind:?} {format:?}");
                if kind == BodyNoteKind::Footnote {
                    assert_eq!(sorted_marks(&opened), [1, 2], "{kind:?} {format:?}");
                }
            }
            // Taking the note away renumbers the other.
            document.delete_nested_cell_note(&address, ka).unwrap();
            assert!(document.nested_cell_notes(&address).is_empty(), "{kind:?}");
            assert_eq!(document.nested_cell_text(&address), Ok("가나"), "{kind:?}");
            if kind == BodyNoteKind::Footnote {
                assert_eq!(sorted_marks(&document), [1], "{kind:?}");
            }
            // A block over the mark takes the note away with its text.
            document.add_nested_cell_note(&address, ka, kind).unwrap();
            assert_eq!(document.type_nested_cell_text(&address, ka.."가나".len(), "Q"), Ok(ka + 1), "{kind:?}");
            assert_eq!(document.nested_cell_text(&address), Ok("가Q"), "{kind:?}");
            assert!(document.nested_cell_notes(&address).is_empty(), "{kind:?}");
        }
    }

    /// The character after a cell's note mark erased (BackSpace after 나 in `가[각주]나`, or Delete
    /// on the mark's back side) leaves the mark, as a block from the mark's back side does in
    /// Hangul 2024 (12-18); a block from its front side still takes it.
    #[test]
    fn the_character_after_a_cell_note_mark_erased_leaves_the_mark() {
        let (mut document, cell) = table((0, 0));
        let ka = "가".len();
        document.add_cell_footnote(CellTextPosition { paragraph: cell, byte: ka }).unwrap();
        let edit = document.erase_cell_text_after_marks(CellTextRange { paragraph: cell, bytes: ka.."가나".len() }).unwrap();
        assert_eq!(edit.caret, CellTextPosition { paragraph: cell, byte: ka });
        assert_eq!(document.cell_paragraph_text(cell), Ok("가"));
        assert_eq!(document.cell_notes(cell), [(ka, BodyNoteKind::Footnote)]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let opened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!((opened.cell_paragraph_text(cell), opened.cell_notes(cell)), (Ok("가"), vec![(ka, BodyNoteKind::Footnote)]), "{format:?}");
        }
        // A mark at the end of the erased range stays too.
        assert!(document.erase_cell_text_after_marks(CellTextRange { paragraph: cell, bytes: 0..ka }).is_ok());
        assert_eq!(document.cell_paragraph_text(cell), Ok(""));
        assert_eq!(document.cell_notes(cell), [(0, BodyNoteKind::Footnote)], "the mark after the range stays");
    }

    /// Enter in front of a nested cell's note mark takes the mark into the new paragraph, and
    /// after it leaves it, as in a table cell (Hangul 2024, 12-17); both are saved that way.
    #[test]
    fn enter_at_a_nested_cell_note_mark_splits_on_the_caret_side() {
        for after in [false, true] {
            let (mut document, address, _) = nested();
            let ka = "가".len();
            document.add_nested_cell_note(&address, ka, BodyNoteKind::Footnote).unwrap();
            let next = document.split_nested_cell_paragraph(&address, ka, after).unwrap();
            assert_eq!(next.path[1].paragraph, 1, "{after}");
            let (kept, carried) = if after { (vec![(ka, BodyNoteKind::Footnote)], vec![]) } else { (vec![], vec![(0, BodyNoteKind::Footnote)]) };
            let check = |opened: &crate::Document, label: &str| {
                assert_eq!((opened.nested_cell_text(&address), opened.nested_cell_text(&next)), (Ok("가"), Ok("나")), "{after} {label}");
                assert_eq!((opened.nested_cell_notes(&address), opened.nested_cell_notes(&next)), (kept.clone(), carried.clone()), "{after} {label}");
                assert_eq!(sorted_marks(opened), [1], "{after} {label}");
            };
            check(&document, "open");
            check(&open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap(), "hwp");
            check(&open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap(), "hwpx");
        }
    }

    /// A block chosen in a table cell from a note mark's back side (Shift+→ after the mark in
    /// `가[각주]나`) erased or typed over leaves the mark, the typed text after it, as Hangul 2024
    /// does in a nested cell (12-18); one edit, saved that way.
    #[test]
    fn a_cell_block_from_a_mark_back_side_typed_over_keeps_the_mark() {
        let (mut document, cell) = table((0, 0));
        let ka = "가".len();
        document.add_cell_footnote(CellTextPosition { paragraph: cell, byte: ka }).unwrap();
        let edit = document.replace_cell_text_after_marks(CellTextRange { paragraph: cell, bytes: ka.."가나".len() }, "Y").unwrap();
        assert_eq!(edit.caret, CellTextPosition { paragraph: cell, byte: ka + 1 });
        assert_eq!(document.cell_paragraph_text(cell), Ok("가Y"));
        assert_eq!(document.cell_notes(cell), [(ka, BodyNoteKind::Footnote)], "the mark stays in front of Y");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let opened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!((opened.cell_paragraph_text(cell), opened.cell_notes(cell)), (Ok("가Y"), vec![(ka, BodyNoteKind::Footnote)]), "{format:?}");
        }
        // With no mark at the block's start the text simply replaces it.
        let edit = document.replace_cell_text_after_marks(CellTextRange { paragraph: cell, bytes: 0..ka }, "Z").unwrap();
        assert_eq!(edit.caret, CellTextPosition { paragraph: cell, byte: 1 });
        assert_eq!(document.cell_paragraph_text(cell), Ok("ZY"));
        assert_eq!(document.cell_notes(cell), [(1, BodyNoteKind::Footnote)]);
    }

    /// Enter over a block in a nested cell takes the block away and splits where it began: from a
    /// mark's front side the mark goes with the block, from its back side it stays (12-18).
    #[test]
    fn enter_over_a_nested_cell_block_takes_it_away_and_splits() {
        for after in [false, true] {
            let (mut document, address, _) = nested();
            let ka = "가".len();
            document.type_nested_cell_text(&address, "가나".len().."가나".len(), "다").unwrap();
            document.add_nested_cell_note(&address, ka, BodyNoteKind::Footnote).unwrap();
            let next = document.split_nested_cell_paragraph_over(&address, ka.."가나".len(), after).unwrap();
            assert_eq!((document.nested_cell_text(&address), document.nested_cell_text(&next)), (Ok("가"), Ok("다")), "{after}");
            let kept = if after { vec![(ka, BodyNoteKind::Footnote)] } else { vec![] };
            assert_eq!(document.nested_cell_notes(&address), kept, "{after}");
            assert!(document.nested_cell_notes(&next).is_empty(), "{after}");
            assert_eq!(sorted_marks(&document).len(), usize::from(after), "{after}");
        }
    }

    /// Enter in a nested cell paragraph holding a 글자 겹치기 next to a note splits it too (it was
    /// refused): the 글자 겹치기 in front of the caret stays and the text after it goes down.
    #[test]
    fn enter_in_a_nested_cell_with_a_char_overlap_splits() {
        for after in [true, false] {
            let (mut document, address, _) = nested();
            let ka = "가".len();
            document.insert_nested_cell_char_overlap(&address, ka..ka, "12", 1, -3, false).unwrap();
            let next = document.split_nested_cell_paragraph(&address, ka, after).unwrap();
            let counts = if after { (1, 0) } else { (0, 1) };
            let check = |opened: &crate::Document, label: &str| {
                assert_eq!((opened.nested_cell_text(&address), opened.nested_cell_text(&next)), (Ok("가"), Ok("나")), "{after} {label}");
                let found = (opened.nested_cell_char_overlaps(&address).len(), opened.nested_cell_char_overlaps(&next).len());
                assert_eq!(found, counts, "{after} {label}");
            };
            check(&document, "open");
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                check(&open_document(&document.encode(format).unwrap()).unwrap(), &format!("{format:?}"));
            }
        }
    }

    /// A body table over pages with a table in a cell of its first row and one in a cell of its
    /// last row, each holding a footnote: Hangul 2024 draws both at the foot of the page where the
    /// table ends (12-19, a private COM instance's own window caught with PrintWindow while each
    /// note was edited: 130 rows over three pages, the notes of rows 1, 61 and 130 all on page 3),
    /// and that page's footnote views name each note's nested cell.
    #[test]
    fn nested_cell_footnotes_of_a_table_over_pages_go_where_it_ends() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        let rows = 90;
        let table = document.insert_table_with_width(TextPosition { paragraph: body, byte: 0 }, rows, 1, PageLength(41954)).unwrap().table;
        let mut addresses = Vec::new();
        for row in [0, rows - 1] {
            let cell = CellParagraph { table, row, column: 0, paragraph: 0 };
            let inner = document.insert_table_in_cell(CellTextPosition { paragraph: cell, byte: 0 }, 1, 1).unwrap();
            let outer = inner.parent;
            let address = crate::NestedCellAddress { anchor: table.anchor, path: vec![
                crate::CellPathStep { control: table.control, row: outer.row, column: outer.column, paragraph: outer.paragraph },
                crate::CellPathStep { control: inner.control, row: 0, column: 0, paragraph: 0 },
            ] };
            document.type_nested_cell_text(&address, 0..0, "가").unwrap();
            document.add_nested_cell_note(&address, "가".len(), BodyNoteKind::Footnote).unwrap();
            addresses.push(address);
        }
        let pages = document.view_page_count();
        assert!(pages >= 2, "the table goes over pages: {pages}");
        for page in 0..pages - 1 {
            assert!(document.page_nested_cell_footnote_views(page).map_or(true, |views| views.is_empty()), "no note on page {page}");
        }
        let last = document.page_nested_cell_footnote_views(pages - 1).unwrap();
        assert_eq!(last.iter().map(|view| (view.address.clone(), view.byte, view.number)).collect::<Vec<_>>(),
            [(addresses[0].clone(), "가".len(), 1), (addresses[1].clone(), "가".len(), 2)], "both notes are drawn where the table ends");
        // The direct cell views of that page read no nested note, and are not refused.
        assert!(document.page_cell_footnote_views(pages - 1).unwrap().is_empty());
    }

    /// The same with footnotes in the table's own cells (12-19, Hangul 2024 as above).
    #[test]
    fn cell_footnotes_of_a_table_over_pages_go_where_it_ends() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        let rows = 90;
        let table = document.insert_table_with_width(TextPosition { paragraph: body, byte: 0 }, rows, 1, PageLength(41954)).unwrap().table;
        let mut cells = Vec::new();
        for row in [0, rows - 1] {
            let cell = CellParagraph { table, row, column: 0, paragraph: 0 };
            document.replace_cell_text(CellTextRange { paragraph: cell, bytes: 0..0 }, "가").unwrap();
            document.add_cell_footnote(CellTextPosition { paragraph: cell, byte: "가".len() }).unwrap();
            cells.push(cell);
        }
        let pages = document.view_page_count();
        assert!(pages >= 2, "the table goes over pages: {pages}");
        assert!(document.page_cell_footnote_views(0).map_or(true, |views| views.is_empty()), "no note on the first page");
        let last = document.page_cell_footnote_views(pages - 1).unwrap();
        assert_eq!(last.iter().map(|view| (view.cell, view.number)).collect::<Vec<_>>(), [(cells[0], 1), (cells[1], 2)]);
    }

    /// A table whose last page part would reach down past a long footnote of one of its cells
    /// (or of a table in one of its cells): that part is shortened to make room for the notes at
    /// the foot, as Hangul 2024 draws the table's tail above its notes (12-19); before, the part
    /// ran into the notes.
    #[test]
    fn the_last_page_part_of_a_table_makes_room_for_its_notes() {
        use ::rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
        fn texts(node: &RenderNode, out: &mut String) {
            if let RenderNodeType::TextRun(run) = &node.node_type {
                out.push_str(run.display_or_text());
            }
            for child in &node.children {
                texts(child, out);
            }
        }
        fn table_bottom(node: &RenderNode) -> f64 {
            if matches!(node.node_type, RenderNodeType::FootnoteArea) {
                return 0.0;
            }
            let own = if matches!(&node.node_type, RenderNodeType::Table(_)) { node.bbox.y + node.bbox.height } else { 0.0 };
            node.children.iter().map(table_bottom).fold(own, f64::max)
        }
        let body = BodyParagraph { section: 0, paragraph: 0 };
        // A row count whose last page part reaches low on its page.
        let low_rows = (60..140).step_by(2).find(|&rows| {
            let mut document = new_document(NewDocument::default()).unwrap();
            document.insert_table_with_width(TextPosition { paragraph: body, byte: 0 }, rows, 1, PageLength(41954)).unwrap();
            let pages = document.view_page_count();
            let tree = document.inner.core.build_page_render_tree(document.inner.core.page_count() - 1).unwrap();
            pages >= 2 && table_bottom(&tree.root) > tree.root.bbox.height * 0.8
        }).expect("a row count ending low on a page");
        for nested in [false, true] {
            let mut document = new_document(NewDocument::default()).unwrap();
            let table = document.insert_table_with_width(TextPosition { paragraph: body, byte: 0 }, low_rows, 1, PageLength(41954)).unwrap().table;
            let cell = CellParagraph { table, row: 3, column: 0, paragraph: 0 };
            let long = "주석글 ".repeat(60);
            if nested {
                let inner = document.insert_table_in_cell(CellTextPosition { paragraph: cell, byte: 0 }, 1, 1).unwrap();
                let outer = inner.parent;
                let address = crate::NestedCellAddress { anchor: table.anchor, path: vec![
                    crate::CellPathStep { control: table.control, row: outer.row, column: outer.column, paragraph: outer.paragraph },
                    crate::CellPathStep { control: inner.control, row: 0, column: 0, paragraph: 0 },
                ] };
                document.type_nested_cell_text(&address, 0..0, "가").unwrap();
                document.add_nested_cell_note(&address, "가".len(), BodyNoteKind::Footnote).unwrap();
                let end = document.nested_cell_note_text(&address, "가".len()).unwrap().len();
                document.replace_nested_cell_note_text(&address, "가".len(), end..end, &long).unwrap();
            } else {
                document.replace_cell_text(CellTextRange { paragraph: cell, bytes: 0..0 }, "가").unwrap();
                let at = CellTextPosition { paragraph: cell, byte: "가".len() };
                document.add_cell_footnote(at).unwrap();
                let end = document.cell_note_text(at).unwrap().len();
                document.replace_cell_note_text(at, end..end, &long).unwrap();
            }
            // Each page's note area (its top and whether it holds the note's text) and the bottom
            // of the body table drawn on it, from the page's render tree.
            let pages = document.inner.core.page_count();
            let found = (0..pages).map(|page| {
                let tree = document.inner.core.build_page_render_tree(page).unwrap();
                fn area_of(node: &RenderNode) -> Option<&RenderNode> {
                    if matches!(node.node_type, RenderNodeType::FootnoteArea) { return Some(node); }
                    node.children.iter().find_map(area_of)
                }
                let area = area_of(&tree.root).map(|node| {
                    let mut text = String::new();
                    texts(node, &mut text);
                    (node.bbox.y, node.bbox.y + node.bbox.height, text.contains('석'))
                });
                let views = if nested { document.page_nested_cell_footnote_views(page).map(|views| views.len()) } else { document.page_cell_footnote_views(page).map(|views| views.len()) };
                (area, table_bottom(&tree.root), format!("{views:?}"))
            }).collect::<Vec<_>>();
            let held = found.iter().enumerate().filter(|(_, (area, _, _))| area.is_some_and(|(_, _, note)| note)).map(|(page, _)| page as u32).collect::<Vec<_>>();
            assert_eq!(held, [pages - 1], "{nested}: the note is on the last page: {found:?}");
            let (Some((note_top, _, _)), bottom, _) = found[pages as usize - 1].clone() else { unreachable!() };
            assert!(bottom > 0.0, "{nested}: the table ends on the last page: {found:?}");
            assert!(bottom <= note_top + 0.5, "{nested}: the table part ends above the notes: {found:?}");
        }
    }

    /// A note goes into a nested cell paragraph that already holds a 글자 겹치기 (`가[겹]나`), at
    /// its start and end and on either side of the 글자 겹치기, as Hangul 2024 puts it there (12-19,
    /// saved HWPX: from the front side `가[주][겹]나`, from the back side `가[겹][주]나`).
    #[test]
    fn a_note_goes_into_a_nested_cell_paragraph_holding_a_char_overlap() {
        let ka = "가".len();
        for (at, after) in [(0, true), (ka, false), (ka, true), ("가나".len(), true)] {
            let (mut document, address, _) = nested();
            document.insert_nested_cell_char_overlap(&address, ka..ka, "12", 1, -3, false).unwrap();
            assert_eq!(document.add_nested_cell_note_beside(&address, at, BodyNoteKind::Footnote, after), Ok(at), "{at} {after}");
            let check = |opened: &crate::Document, label: &str| {
                assert_eq!(opened.nested_cell_notes(&address), [(at, BodyNoteKind::Footnote)], "{at} {after} {label}");
                assert_eq!(opened.nested_cell_char_overlaps(&address).len(), 1, "{at} {after} {label}");
                assert_eq!(opened.nested_cell_text(&address), Ok("가나"), "{at} {after} {label}");
                let (paragraph, _) = super::super::nested_cell::resolve_with(&opened.inner.core, &address, true).unwrap();
                let order = paragraph.controls.iter().filter_map(|control| match control {
                    ::rhwp::model::control::Control::Footnote(_) => Some('주'),
                    ::rhwp::model::control::Control::CharOverlap(_) => Some('겹'),
                    _ => None,
                }).collect::<String>();
                let expected = if at < ka || (at == ka && !after) { "주겹" } else { "겹주" };
                assert_eq!(order, expected, "{at} {after} {label}");
            };
            check(&document, "open");
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                check(&open_document(&document.encode(format).unwrap()).unwrap(), &format!("{format:?}"));
            }
        }
    }
}
