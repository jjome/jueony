//! A plain table cell that holds more than one paragraph, edited as Hangul 2024 edits it (12-16):
//! Enter splits the caret's paragraph, and BackSpace, Delete or typing over a block that crosses
//! paragraphs of the cell joins them in one edit.
//!
//! 덧말 go with their text (Hangul 2024, 12-17, a 덧말 in the middle paragraph of a three-paragraph
//! cell): Enter on the 덧말's front side takes it into the new paragraph and on its back side
//! leaves it, BackSpace at a paragraph's start brings the paragraph's 덧말 along, and a block that
//! holds a 덧말 takes it away. The core's split leaves 덧말 in the first paragraph and its delete
//! does not know them, so they are taken out first and put back where they belong.

use ::rhwp::model::control::{Control, FieldType, Ruby};
use ::rhwp::model::paragraph::Paragraph;

use super::cell_fields;
use super::sources::{supports_cell_paragraph_source, supports_cell_source, supports_ruby_cell_paragraph, supports_table_sources};
use super::*;

/// A 덧말 of a cell paragraph: its text scalar, its control index and the control.
type CellParagraphRuby = (usize, usize, Ruby);

fn paragraph_rubies(paragraph: &Paragraph) -> Vec<CellParagraphRuby> {
    paragraph.controls.iter().zip(paragraph.control_text_positions()).enumerate()
        .filter_map(|(index, (control, position))| match control {
            Control::Ruby(ruby) => Some((position, index, ruby.clone())),
            _ => None,
        })
        .collect()
}

/// Where the controls the core's split counts as one character each (각주/미주 marks and 글자
/// 겹치기) stand in a paragraph, and whether each is a 각주/미주 mark.
fn split_marks(paragraph: &Paragraph) -> Vec<(usize, bool)> {
    paragraph.controls.iter().zip(paragraph.control_text_positions())
        .filter_map(|(control, position)| match control {
            Control::Footnote(_) | Control::Endnote(_) => Some((position, true)),
            Control::CharOverlap(_) => Some((position, false)),
            _ => None,
        })
        .collect()
}

/// The 각주/미주 marks of `marks` (text scalars).
fn note_slots(marks: &[(usize, bool)]) -> Vec<usize> {
    marks.iter().filter(|(_, note)| *note).map(|(scalar, _)| *scalar).collect()
}

/// A plain cell: its index in its table and its paragraphs' texts and 덧말.
struct PlainCell {
    index: usize,
    texts: Vec<String>,
    rubies: Vec<Vec<CellParagraphRuby>>,
    /// Each paragraph's [`split_marks`].
    marks: Vec<Vec<(usize, bool)>>,
    /// Each paragraph's fields (a 상호 참조 put in the cell, 12-17).
    fields: Vec<Vec<(usize, usize, FieldType)>>,
}

/// The cell's index in its table and its paragraphs' texts, when every paragraph is text (with 덧말).
fn plain_cell(core: &DocumentCore, target: CellParagraph) -> Result<PlainCell, EditDocumentError> {
    let missing = EditDocumentError::ParagraphNotFound;
    let unsupported = EditDocumentError::UnsupportedContent;
    let host = body_paragraph(core, target.table.anchor).ok_or(missing)?;
    let table = body_table(core, target.table).ok_or(missing)?;
    if !supports_table_sources(host) || table.common.locked {
        return Err(unsupported);
    }
    let (index, cell) = super::caret_cell(table, target.row, target.column)?;
    if !supports_cell_source(cell) {
        return Err(unsupported);
    }
    if target.paragraph >= cell.paragraphs.len() {
        return Err(missing);
    }
    let text_paragraph = |paragraph: &Paragraph| {
        supports_cell_paragraph_source(paragraph)
            || (supports_ruby_cell_paragraph(paragraph) && paragraph.field_ranges.is_empty())
            || cell_fields::is_field_paragraph(paragraph)
    };
    if !cell.paragraphs.iter().all(text_paragraph) {
        return Err(unsupported);
    }
    Ok(PlainCell {
        index,
        texts: cell.paragraphs.iter().map(|paragraph| paragraph.text.clone()).collect(),
        rubies: cell.paragraphs.iter().map(paragraph_rubies).collect(),
        marks: cell.paragraphs.iter().map(split_marks).collect(),
        fields: cell.paragraphs.iter().map(field_slots).collect(),
    })
}

/// Where a paragraph's fields stand (text scalars) and what they are, for checking an edit.
fn field_slots(paragraph: &Paragraph) -> Vec<(usize, usize, FieldType)> {
    cell_fields::field_spans(paragraph).unwrap_or_default().into_iter().map(|span| (span.start, span.end, span.kind)).collect()
}

/// The fields of `slots` from `from` on, `by` scalars earlier.
fn fields_moved(slots: &[(usize, usize, FieldType)], from: usize, by: usize) -> Vec<(usize, usize, FieldType)> {
    slots.iter().filter(|(start, _, _)| *start >= from).map(|&(start, end, kind)| (start - by, end - by, kind)).collect()
}

/// Where the 덧말 of a paragraph stand, for checking an edit.
fn ruby_slots(rubies: &[CellParagraphRuby]) -> Vec<usize> {
    rubies.iter().map(|(scalar, _, _)| *scalar).collect()
}

fn same_cell(left: CellParagraph, right: CellParagraph) -> bool {
    left.table == right.table && left.row == right.row && left.column == right.column
}

impl EngineDocument {
    /// Whether one of the cell's paragraphs from `first` to `last` holds a 쪽 번호.
    fn cell_holds_page_numbers(&self, first: CellParagraph, last: usize) -> bool {
        (first.paragraph..=last).any(|paragraph| {
            super::cell_notes::cell_paragraph(&self.core, CellParagraph { paragraph, ..first })
                .is_ok_and(|(_, paragraph)| cell_page_numbers::holds(paragraph))
        })
    }

    /// Enter in a cell: the caret's paragraph is split there and the caret goes to the start of
    /// the new paragraph after it. A 덧말 at the caret goes along unless the caret is on its back
    /// side (`after_ruby`).
    pub(crate) fn split_cell_paragraph(&mut self, at: CellTextPosition, after_ruby: bool) -> Result<CellTextPosition, EditDocumentError> {
        let target = at.paragraph;
        if self.cell_holds_page_numbers(target, target.paragraph) {
            let (_, paragraph) = super::cell_notes::cell_paragraph(&self.core, target)?;
            let scalar = paragraph.text.get(..at.byte).ok_or(EditDocumentError::InvalidRange)?.chars().count();
            let place = cell_page_numbers::cell_place(&self.core, target)?;
            self.atomic_edit(|core| cell_page_numbers::split(core, &place, scalar).map(drop))?;
            return Ok(CellTextPosition { paragraph: CellParagraph { paragraph: target.paragraph + 1, ..target }, byte: 0 });
        }
        let PlainCell { index: cell_index, texts, rubies, marks, fields } = plain_cell(&self.core, target)?;
        let text = &texts[target.paragraph];
        let head = text.get(..at.byte).ok_or(EditDocumentError::InvalidRange)?.to_owned();
        let tail = text[at.byte..].to_owned();
        let offset = head.chars().count();
        // Enter on either side of a field splits there and the field goes with its side (Hangul
        // 2024, 12-17); there is no splitting inside one.
        let slots = &fields[target.paragraph];
        if slots.iter().any(|&(start, end, _)| start < offset && offset < end) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let kept: Vec<_> = slots.iter().filter(|(_, end, _)| *end <= offset).copied().collect();
        let carried = fields_moved(slots, offset, offset);
        let TableAddress { anchor, control } = target.table;
        let next = CellParagraph { paragraph: target.paragraph + 1, ..target };
        let (moving, staying): (Vec<_>, Vec<_>) = rubies[target.paragraph].iter().cloned()
            .partition(|(scalar, _, _)| *scalar > offset || (*scalar == offset && !after_ruby));
        // The core splits at a place counting each 각주/미주 mark and 글자 겹치기 as a character:
        // those before the caret, and one at the caret when the caret is on its back side, stay
        // (Hangul 2024, 12-17: Enter in front of a cell's footnote mark takes it into the new
        // paragraph, and after it leaves it).
        let stays = |scalar: usize| scalar < offset || (scalar == offset && after_ruby);
        let split_marks = &marks[target.paragraph];
        let logical = offset + split_marks.iter().filter(|(scalar, _)| stays(*scalar)).count();
        let notes_kept: Vec<usize> = note_slots(split_marks).into_iter().filter(|scalar| stays(*scalar)).collect();
        let notes_carried: Vec<usize> = note_slots(split_marks).into_iter().filter(|scalar| !stays(*scalar)).map(|scalar| scalar - offset).collect();
        self.atomic_edit(|core| {
            let failed = |_| EditDocumentError::EditFailed;
            for (_, index, _) in moving.iter().rev() {
                core.delete_ruby_in_cell_native(anchor.section, anchor.paragraph, control, cell_index, target.paragraph, *index)
                    .map_err(failed)?;
            }
            core.split_paragraph_in_cell_native(
                anchor.section, anchor.paragraph, control, cell_index, target.paragraph, logical, None,
            ).map_err(failed)?;
            if !slots.is_empty() {
                for index in [target.paragraph, next.paragraph] {
                    if let Some(paragraph) = cell_fields::StoryAt::cell(target.table, cell_index, index).paragraph_mut(core) {
                        cell_fields::resettle(paragraph);
                    }
                }
            }
            for (scalar, _, ruby) in &moving {
                core.insert_ruby_in_cell_native(anchor.section, anchor.paragraph, control, cell_index, next.paragraph, scalar - offset, ruby.clone())
                    .map_err(failed)?;
            }
            let after = plain_cell(core, target).map_err(|_| EditDocumentError::EditFailed)?;
            let moved: Vec<usize> = moving.iter().map(|(scalar, _, _)| scalar - offset).collect();
            if after.index != cell_index || after.texts.len() != texts.len() + 1
                || after.texts[target.paragraph] != head || after.texts[next.paragraph] != tail
                || ruby_slots(&after.rubies[target.paragraph]) != ruby_slots(&staying)
                || ruby_slots(&after.rubies[next.paragraph]) != moved
                || after.fields[target.paragraph] != kept || after.fields[next.paragraph] != carried
                || note_slots(&after.marks[target.paragraph]) != notes_kept || note_slots(&after.marks[next.paragraph]) != notes_carried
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
        if self.cell_holds_page_numbers(start.paragraph, end.paragraph.paragraph) {
            let scalar = |core: &DocumentCore, at: CellTextPosition| -> Result<usize, EditDocumentError> {
                let (_, paragraph) = super::cell_notes::cell_paragraph(core, at.paragraph)?;
                Ok(paragraph.text.get(..at.byte).ok_or(EditDocumentError::InvalidRange)?.chars().count())
            };
            let (from, to) = (scalar(&self.core, start)?, scalar(&self.core, end)?);
            let place = cell_page_numbers::cell_place(&self.core, start.paragraph)?;
            self.atomic_edit(|core| cell_page_numbers::join(core, &place, from, end.paragraph.paragraph, to, replacement))?;
            return Ok(AppliedCellEdit {
                changed: true, caret: CellTextPosition { paragraph: start.paragraph, byte: start.byte + replacement.len() },
            });
        }
        self.atomic_edit(|core| Self::replace_cell_span_in(core, start, end, replacement))
    }

    /// [`Self::replace_cell_span`] across paragraphs, inside an edit. 각주/미주 marks the block
    /// holds go with it, without asking (Hangul 2024, 12-18: a block from a cell's start to the end
    /// of its second paragraph, a footnote mark in the first, deleted the note with the text); a
    /// mark ending the first paragraph stays when the block starts after it, as BackSpace at the
    /// next paragraph's start joins them with the mark kept.
    fn replace_cell_span_in(
        core: &mut DocumentCore, start: CellTextPosition, end: CellTextPosition, replacement: &str,
    ) -> Result<AppliedCellEdit, EditDocumentError> {
        let PlainCell { index: cell_index, texts, rubies, marks, fields } = plain_cell(core, end.paragraph)?;
        {
            let (first, last) = (start.paragraph.paragraph, end.paragraph.paragraph);
            let offset = texts[first].get(..start.byte).ok_or(EditDocumentError::InvalidRange)?.chars().count();
            let first_length = texts[first].chars().count();
            let end_scalar = texts[last].get(..end.byte).ok_or(EditDocumentError::InvalidRange)?.chars().count();
            let taken = |paragraph: usize, scalar: usize| {
                (paragraph > first || scalar > offset || (scalar == offset && offset < first_length))
                    && (paragraph < last || scalar < end_scalar)
            };
            let TableAddress { anchor, control } = start.paragraph.table;
            let mut removed = false;
            for paragraph in (first..=last).rev() {
                let (_, source) = super::cell_notes::cell_paragraph(core, CellParagraph { paragraph, ..start.paragraph })?;
                let held: Vec<usize> = super::cell_notes::note_controls(source).into_iter()
                    .filter(|&(scalar, _)| taken(paragraph, scalar)).map(|(_, index)| index).collect();
                for index in held.into_iter().rev() {
                    core.delete_note_in_cell_native(anchor.section, anchor.paragraph, control, cell_index, paragraph, index)
                        .map_err(|_| EditDocumentError::EditFailed)?;
                    removed = true;
                }
            }
            if removed {
                return Self::replace_cell_span_in(core, start, end, replacement);
            }
        }
        let (first, last) = (start.paragraph.paragraph, end.paragraph.paragraph);
        let first_text = &texts[first];
        let last_text = &texts[last];
        let (head, _) = replacement_source(first_text, &(start.byte..first_text.len()), replacement)?;
        last_text.get(..end.byte).ok_or(EditDocumentError::InvalidRange)?;
        let tail = &last_text[end.byte..];
        let expected = format!("{head}{replacement}{tail}");
        let offset = head.chars().count();
        let first_length = first_text.chars().count();
        let end_scalar = last_text[..end.byte].chars().count();
        let replaced = replacement.chars().count();
        // Fields stay whole: the block may end against one but not take any (Hangul asks before a
        // field goes); those it leaves join the paragraph where their text lands.
        let untouched = fields[first].iter().all(|(_, field_end, _)| *field_end <= offset)
            && fields[first + 1..last].iter().all(Vec::is_empty)
            && fields[last].iter().all(|(field_start, _, _)| *field_start >= end_scalar);
        // A block that joins paragraphs holding 각주/미주 marks keeps them all (BackSpace at the
        // start of a paragraph after one split at a mark); one that would take a mark is refused.
        let first_marks = note_slots(&marks[first]);
        let last_marks = note_slots(&marks[last]);
        let notes_untouched = first_marks.iter().all(|&scalar| scalar < offset || (scalar == offset && offset == first_length))
            && marks[first + 1..last].iter().all(|list| note_slots(list).is_empty())
            && last_marks.iter().all(|&scalar| scalar > end_scalar || (scalar == end_scalar && replaced == 0));
        if !untouched || !notes_untouched {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let note_count = first_marks.len() + last_marks.len();
        let joined_fields: Vec<(usize, usize, FieldType)> = fields[first].iter().copied()
            .chain(fields[last].iter().map(|&(field_start, field_end, kind)| {
                (field_start + offset + replaced - end_scalar, field_end + offset + replaced - end_scalar, kind)
            }))
            .collect();
        // The 덧말 the block leaves: those before it in the first paragraph (a block that deletes
        // nothing there keeps the one at its end) and those at or after its end in the last, in
        // order, where they stand in the joined paragraph.
        let mut kept: Vec<(usize, Ruby)> = rubies[first].iter()
            .filter(|(scalar, _, _)| *scalar < offset || (offset == first_length && *scalar == offset))
            .map(|(scalar, _, ruby)| (*scalar, ruby.clone()))
            .collect();
        kept.extend(rubies[last].iter().filter(|(scalar, _, _)| *scalar >= end_scalar)
            .map(|(scalar, _, ruby)| (offset + replaced + scalar - end_scalar, ruby.clone())));
        let held = rubies[first..=last].iter().any(|list| !list.is_empty());
        let TableAddress { anchor, control } = start.paragraph.table;
        let delete = |core: &mut DocumentCore, paragraph: usize, from: usize, count: usize| {
            if count == 0 {
                return Ok(());
            }
            core.delete_text_in_cell_native(anchor.section, anchor.paragraph, control, cell_index, paragraph, from, count)
                .map(|_| ()).map_err(|_| EditDocumentError::EditFailed)
        };
        {
            // The 덧말 come out first and go back into the joined paragraph at the end.
            for (paragraph, list) in rubies.iter().enumerate().take(last + 1).skip(first) {
                for (_, index, _) in list.iter().rev() {
                    core.delete_ruby_in_cell_native(anchor.section, anchor.paragraph, control, cell_index, paragraph, *index)
                        .map_err(|_| EditDocumentError::EditFailed)?;
                }
            }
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
            if !joined_fields.is_empty() {
                if let Some(paragraph) = cell_fields::StoryAt::cell(start.paragraph.table, cell_index, first).paragraph_mut(core) {
                    cell_fields::resettle(paragraph);
                }
            }
            if !replacement.is_empty() {
                core.insert_text_in_cell_native(anchor.section, anchor.paragraph, control, cell_index, first, offset, replacement)
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            for (scalar, ruby) in &kept {
                core.insert_ruby_in_cell_native(anchor.section, anchor.paragraph, control, cell_index, first, *scalar, ruby.clone())
                    .map_err(|_| EditDocumentError::EditFailed)?;
            }
            let after = plain_cell(core, start.paragraph).map_err(|_| EditDocumentError::EditFailed)?;
            let slots: Vec<usize> = kept.iter().map(|(scalar, _)| *scalar).collect();
            if after.index != cell_index || after.texts.len() != texts.len() - (last - first) || after.texts[first] != expected
                || (held && ruby_slots(&after.rubies[first]) != slots) || after.fields[first] != joined_fields
                || note_slots(&after.marks[first]).len() != note_count
            {
                return Err(EditDocumentError::EditFailed);
            }
            Ok(AppliedCellEdit {
                changed: true,
                caret: CellTextPosition { paragraph: start.paragraph, byte: start.byte + replacement.len() },
            })
        }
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
                caret = document.split_cell_paragraph(caret, false).unwrap();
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

    /// Hangul 2024 (12-17): with 가나다 / 라[마바]사 / 아자, the 덧말 마바 over "ma", Enter on its
    /// front side takes it down and on its back side leaves it, BackSpace at 라's start brings it
    /// along, a block ending before it keeps it and a block over it takes it away.
    #[test]
    fn rubies_go_with_their_text_when_cell_paragraphs_split_and_join_like_hangul() {
        let ruby_cell = || {
            let (mut document, table) = three_paragraph_cell();
            let middle = CellParagraph { table, row: 0, column: 0, paragraph: 1 };
            document.insert_cell_ruby(crate::CellTextRange { paragraph: middle, bytes: 3..9 }, "마바", "ma", false, 0).unwrap();
            (document, table)
        };
        let at = |table, paragraph, byte| CellTextPosition { paragraph: CellParagraph { table, row: 0, column: 0, paragraph }, byte };
        let rubies = |document: &Document, table| -> Vec<Vec<usize>> {
            (0..texts(document, table).len()).map(|paragraph| {
                document.cell_rubies(CellParagraph { table, row: 0, column: 0, paragraph }).iter().map(|ruby| ruby.at.byte).collect()
            }).collect()
        };
        let (document, table) = ruby_cell();
        assert_eq!((texts(&document, table), rubies(&document, table)), (vec!["가나다".to_owned(), "라사".into(), "아자".into()], vec![vec![], vec![3], vec![]]));
        assert!(document.cell_caret_rect(at(table, 2, 0)).is_ok(), "every paragraph keeps the caret");

        // Enter on the 덧말's front side, on its back side, and before 라.
        let (mut document, table) = ruby_cell();
        assert_eq!(document.split_cell_paragraph(at(table, 1, 3), false).unwrap(), at(table, 2, 0));
        assert_eq!(texts(&document, table), ["가나다", "라", "사", "아자"]);
        assert_eq!(rubies(&document, table), [vec![], vec![], vec![0usize], vec![]]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let opened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!((texts(&opened, table), rubies(&opened, table)), (texts(&document, table), rubies(&document, table)), "{format:?}");
            assert_eq!(opened.cell_rubies(CellParagraph { table, row: 0, column: 0, paragraph: 2 })[0].main, "마바");
        }
        let (mut document, table) = ruby_cell();
        document.split_cell_paragraph(at(table, 1, 3), true).unwrap();
        assert_eq!(rubies(&document, table), [vec![], vec![3usize], vec![], vec![]]);
        let (mut document, table) = ruby_cell();
        document.split_cell_paragraph(at(table, 1, 0), false).unwrap();
        assert_eq!((texts(&document, table), rubies(&document, table)), (vec!["가나다".to_owned(), "".into(), "라사".into(), "아자".into()], vec![vec![], vec![], vec![3], vec![]]));

        // BackSpace at 라's start and Delete at 사's end join with the 덧말 in place.
        let (mut document, table) = ruby_cell();
        document.replace_cell_span(at(table, 0, 9), at(table, 1, 0), "").unwrap();
        assert_eq!((texts(&document, table), rubies(&document, table)), (vec!["가나다라사".to_owned(), "아자".into()], vec![vec![12], vec![]]));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let opened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(rubies(&opened, table), [vec![12usize], vec![]], "{format:?}");
        }
        let (mut document, table) = ruby_cell();
        document.replace_cell_span(at(table, 1, 6), at(table, 2, 0), "").unwrap();
        assert_eq!((texts(&document, table), rubies(&document, table)), (vec!["가나다".to_owned(), "라사아자".into()], vec![vec![], vec![3]]));

        // A block from 가| to 라| keeps it; typing over it puts the text before it; a block over it
        // takes it away.
        let (mut document, table) = ruby_cell();
        document.replace_cell_span(at(table, 0, 3), at(table, 1, 3), "").unwrap();
        assert_eq!((texts(&document, table), rubies(&document, table)), (vec!["가사".to_owned(), "아자".into()], vec![vec![3], vec![]]));
        let (mut document, table) = ruby_cell();
        document.replace_cell_span(at(table, 0, 3), at(table, 1, 3), "X").unwrap();
        assert_eq!((texts(&document, table), rubies(&document, table)), (vec!["가X사".to_owned(), "아자".into()], vec![vec![4], vec![]]));
        let (mut document, table) = ruby_cell();
        document.replace_cell_span(at(table, 0, 3), at(table, 1, 6), "").unwrap();
        assert_eq!((texts(&document, table), rubies(&document, table)), (vec!["가".to_owned(), "아자".into()], vec![vec![], vec![]]));
    }

    #[test]
    fn a_cell_with_a_paragraph_holding_a_table_still_takes_no_caret() {
        let (mut document, table) = three_paragraph_cell();
        let parent = CellParagraph { table, row: 0, column: 0, paragraph: 1 };
        document.insert_table_in_cell(CellTextPosition { paragraph: parent, byte: 0 }, 1, 1).unwrap();
        assert_eq!(document.cell_caret_rect(CellTextPosition { paragraph: CellParagraph { paragraph: 0, ..parent }, byte: 0 }),
            Err(CellGeometryError::UnsupportedContent));
        assert!(document.split_cell_paragraph(CellTextPosition { paragraph: CellParagraph { paragraph: 0, ..parent }, byte: 0 }, false).is_err());
    }
}
