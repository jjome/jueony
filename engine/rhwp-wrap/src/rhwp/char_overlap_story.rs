//! 글자 겹치기 outside the body: in table cells, text boxes, 머리말/꼬리말 and 각주/미주.
//!
//! Hangul 2024 (12-16, a private COM instance running `ComposeChars` with the caret in a table
//! cell, a 각주 and a 머리말): the control goes into that paragraph just as in the body (HWPX
//! `hp:compose` inside `hp:tbl`, `hp:header` and `hp:footNote`, the same `circleType`, `charSz`,
//! `composeType` and ten 글자 모양 slots), Hangul's caret position after it counts its eight units,
//! and the page draws it the same size and way as in the body (a 30 pt ⑫ is 80×79 px at 200 dpi in
//! the body, the 머리말 and the cell alike). The engine stores and lays it out (patch `-xo`).

use ::rhwp::model::control::{CharOverlap, Control};
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::model::shape::ShapeObject;
use ::rhwp::DocumentCore;

use super::{body_paragraph, EngineDocument};
use crate::{BodyNoteKind, BodyParagraph, EditDocumentError, HeaderFooterKind, ModifyData, NestedCellAddress, StoryParagraph};

/// Where the engine finds a story paragraph: section, body paragraph, control, cell (0 for
/// anything but a table) and paragraph.
#[derive(Clone, Copy)]
pub(super) struct Address {
    pub(super) section: usize,
    pub(super) parent: usize,
    pub(super) control: usize,
    pub(super) cell: usize,
    pub(super) paragraph: usize,
}

/// How the selected text of a story paragraph is taken out before the control goes in.
pub(super) enum Story {
    Cell,
    HeaderFooter(bool, u8),
    Note,
}

pub(super) fn text_box_paragraphs(control: &Control) -> Option<&Vec<Paragraph>> {
    match control {
        Control::Shape(shape) if !matches!(shape.as_ref(), ShapeObject::Chart(_) | ShapeObject::Ole(_)) => {
            Some(&shape.drawing()?.text_box.as_ref()?.paragraphs)
        }
        _ => None,
    }
}

/// The paragraph `target` names, where it is, and how its text is edited.
pub(super) fn resolve(core: &DocumentCore, target: StoryParagraph) -> Result<(Address, Story, &Paragraph), EditDocumentError> {
    use EditDocumentError::{ParagraphNotFound, UnsupportedContent};
    let host = |anchor| body_paragraph(core, anchor).ok_or(ParagraphNotFound);
    match target {
        StoryParagraph::Cell(cell) => {
            let table = super::body_table(core, cell.table).ok_or(ParagraphNotFound)?;
            if table.common.locked {
                return Err(UnsupportedContent);
            }
            // A merged cell is named by its first row and column (12-17: Hangul puts a 글자 겹치기
            // in a merged cell's paragraph as in any other cell).
            let (index, owner) = origin_cell(table, cell.row, cell.column)?;
            if !super::sources::supports_cell_source(owner) {
                return Err(UnsupportedContent);
            }
            let paragraph = owner.paragraphs.get(cell.paragraph).ok_or(ParagraphNotFound)?;
            let anchor = cell.table.anchor;
            let address = Address { section: anchor.section, parent: anchor.paragraph, control: cell.table.control, cell: index, paragraph: cell.paragraph };
            Ok((address, Story::Cell, paragraph))
        }
        StoryParagraph::TextBox { owner, paragraph } => {
            let control = host(owner.anchor)?.controls.get(owner.control).ok_or(ParagraphNotFound)?;
            let found = text_box_paragraphs(control).ok_or(ParagraphNotFound)?.get(paragraph).ok_or(ParagraphNotFound)?;
            let address = Address { section: owner.anchor.section, parent: owner.anchor.paragraph, control: owner.control, cell: 0, paragraph };
            Ok((address, Story::Cell, found))
        }
        StoryParagraph::HeaderFooter { owner, paragraph } => {
            let (header, apply_to, paragraphs) = match (host(owner.anchor)?.controls.get(owner.control), owner.kind) {
                (Some(Control::Header(story)), HeaderFooterKind::Header) => (true, story.apply_to, &story.paragraphs),
                (Some(Control::Footer(story)), HeaderFooterKind::Footer) => (false, story.apply_to, &story.paragraphs),
                _ => return Err(ParagraphNotFound),
            };
            let marker = match apply_to {
                ::rhwp::model::header_footer::HeaderFooterApply::Both => 0,
                ::rhwp::model::header_footer::HeaderFooterApply::Even => 1,
                ::rhwp::model::header_footer::HeaderFooterApply::Odd => 2,
            };
            let found = paragraphs.get(paragraph).ok_or(ParagraphNotFound)?;
            let address = Address { section: owner.anchor.section, parent: owner.anchor.paragraph, control: owner.control, cell: 0, paragraph };
            Ok((address, Story::HeaderFooter(header, marker), found))
        }
        StoryParagraph::Note(note) => {
            let paragraphs = match (host(note.anchor)?.controls.get(note.control), note.kind) {
                (Some(Control::Footnote(owner)), BodyNoteKind::Footnote) => &owner.paragraphs,
                (Some(Control::Endnote(owner)), BodyNoteKind::Endnote) => &owner.paragraphs,
                _ => return Err(ParagraphNotFound),
            };
            let found = paragraphs.get(note.paragraph).ok_or(ParagraphNotFound)?;
            let address = Address { section: note.anchor.section, parent: note.anchor.paragraph, control: note.control, cell: 0, paragraph: note.paragraph };
            Ok((address, Story::Note, found))
        }
    }
}

/// The cell whose first row and column are `row` and `column`, merged or not.
pub(super) fn origin_cell(table: &::rhwp::model::table::Table, row: u16, column: u16) -> Result<(usize, &::rhwp::model::table::Cell), EditDocumentError> {
    let missing = EditDocumentError::ParagraphNotFound;
    if row >= table.row_count || column >= table.col_count {
        return Err(missing);
    }
    let index = table.cell_index_at(row, column).ok_or(missing)?;
    let cell = table.cells.get(index).ok_or(missing)?;
    if (cell.row, cell.col) != (row, column) {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok((index, cell))
}

/// A paragraph whose only controls are 글자 겹치기 and 숨은 설명 and that holds nothing else the
/// caret could not pass: text is typed around them (12-18: Hangul 2024 types beside a comment in
/// a cell of a table inside a table cell as in any cell, the caret after 닫기 right after it).
pub(super) fn marks_only(paragraph: &Paragraph) -> bool {
    !paragraph.controls.is_empty()
        && paragraph.controls.iter().all(|control| mark_of(control).is_some() || matches!(control, Control::Equation(_)))
        && paragraph.field_ranges.is_empty()
        && super::sources::supports_ruby_cell_paragraph(paragraph)
}

/// The mark the edit box shows for a control the caret steps over there: [`crate::OVERLAP_MARK`]
/// for a 글자 겹치기 and [`crate::HIDDEN_COMMENT_MARK`] for a 숨은 설명.
fn mark_of(control: &Control) -> Option<char> {
    match control {
        Control::CharOverlap(_) => Some(crate::OVERLAP_MARK),
        Control::HiddenComment(_) => Some(crate::HIDDEN_COMMENT_MARK),
        _ => None,
    }
}

/// Whether `paragraph` starts with a 각주/미주 number (control 0 at text position 0).
fn leading_note_number(paragraph: &Paragraph) -> bool {
    matches!(paragraph.controls.first(), Some(Control::AutoNumber(_))) && paragraph.control_text_positions().first() == Some(&0)
}

/// An inline 조판 부호 the edit box shows as [`crate::CONTROL_MARK`] beside a 숨은 설명 or 글자
/// 겹치기: it stays where it is while text is typed on either side of it (12-19: Hangul 2024 edits
/// a 머리말 holding a 쪽 번호, 날짜 코드 or 누름틀 and a 숨은 설명 on the page with the caret on each
/// side of each). Hyperlinks keep their own typing rules and are left out.
fn fixed_control(control: &Control) -> bool {
    match control {
        Control::AutoNumber(_) | Control::NewNumber(_) | Control::PageNumberPos(_) | Control::Bookmark(_)
        | Control::IndexMark(_) | Control::PageNumCtrl(_) | Control::PageHide(_) | Control::Equation(_) => true,
        Control::Field(field) => field.field_type != ::rhwp::model::control::FieldType::Hyperlink,
        _ => false,
    }
}

/// A paragraph the edit box shows with marks: its controls are 글자 겹치기 and 숨은 설명 (one or
/// more) past a 각주/미주's number when `note`, with other inline 조판 부호 ([`fixed_control`])
/// beside them, and it holds nothing else the caret could not pass.
fn marked_only(paragraph: &Paragraph, note: bool) -> bool {
    let skip = usize::from(note && leading_note_number(paragraph));
    paragraph.controls[skip..].iter().any(|control| mark_of(control).is_some() || matches!(control, Control::Equation(_))) && shown_in_box(paragraph, note)
}

/// [`marked_only`] but for its marks: a paragraph whose controls past a note's number are marks
/// and other inline 조판 부호, which a box of several lines shows beside one holding a mark (12-19:
/// a line left with a 쪽 번호 or a 날짜 코드 and no mark after Enter).
fn shown_in_box(paragraph: &Paragraph, note: bool) -> bool {
    let skip = usize::from(note && leading_note_number(paragraph));
    let marks = &paragraph.controls[skip..];
    // The end of a field begun in an earlier paragraph (Enter inside a field, engine patch
    // `-zzzzzj`) is shown as a fixed mark too.
    let fixed = marks.iter().any(fixed_control) || !paragraph.orphan_field_ends.is_empty();
    // A 새 번호 ending the paragraph after a blank: whether the blank is its own place (read from
    // a stream that gives it one) or a typed blank (HWPX `hp:newNum`, and Hangul 2024's HWP and
    // HWPX of 12-19 alike) the paragraph's stream length tells (`trailing_new_number_owns_blank`).
    // (A 쪽 번호 always has one, below.)
    let length = paragraph.text.chars().count();
    let unknown_number = paragraph.text.ends_with(' ')
        && paragraph.controls.iter().zip(paragraph.control_text_positions()).skip(skip)
            .any(|(control, position)| position == length && matches!(control, Control::NewNumber(_)))
        && trailing_new_number_owns_blank(paragraph).is_none();
    let offsets_kept = paragraph.char_offsets.len() == length;
    !unknown_number
        && marks.iter().all(|control| mark_of(control).is_some() || fixed_control(control))
        && if fixed {
            // Fields keep their ranges as the text around them changes; 차례 표식 and the ends of
            // fields begun earlier keep their places too (engine patch `-zzzzzj`).
            !box_unmapped_metadata(paragraph) && offsets_kept
        } else {
            !super::has_unmapped_annotations(paragraph)
                || (paragraph.field_ranges.is_empty() && !box_unmapped_metadata(paragraph) && offsets_kept)
        }
        && !paragraph.text.chars().any(|ch| ch.is_control() && ch != '\t' && ch != '\n')
}

/// What of a paragraph the box's edits cannot keep: range tags, 형광펜 and revision data. 차례
/// 표식 and the ends of fields begun in an earlier paragraph are kept by the engine's gap edits
/// (patch `-zzzzzj`), which the box uses for any paragraph holding them.
fn box_unmapped_metadata(paragraph: &Paragraph) -> bool {
    let extended_revision = paragraph.raw_header_extra.get(10..).is_some_and(|extension| extension.iter().any(|&byte| byte != 0));
    !paragraph.range_tags.is_empty() || !paragraph.markpen_marks.is_empty() || extended_revision
}

/// Whether the blank ending `paragraph` is the place of the 새 번호 standing after it: `Some(true)`
/// when the paragraph's stream (its `char_count`) gives that blank the number's eight units,
/// `Some(false)` when the blank is a typed one before the number's own slot, `None` when there is
/// no such number or the stream fits neither (engine patch `-zzzzzj`'s
/// `trailing_number_placeholder`).
pub(super) fn trailing_new_number_owns_blank(paragraph: &Paragraph) -> Option<bool> {
    let length = paragraph.text.chars().count();
    if length == 0 || paragraph.char_offsets.len() != length || !paragraph.text.ends_with(' ') {
        return None;
    }
    let positions = paragraph.control_text_positions();
    let index = positions.iter().position(|&position| position == length)?;
    if !matches!(paragraph.controls.get(index), Some(Control::NewNumber(_))) {
        return None;
    }
    let last = *paragraph.char_offsets.last()?;
    let slots = (positions.iter().filter(|&&position| position == length).count()
        + paragraph.field_ranges.iter().filter(|range| range.end_char_idx == length).count()
        + paragraph.orphan_field_ends.iter().filter(|end| end.char_idx == length).count()
        + paragraph.title_marks.iter().filter(|mark| mark.char_idx == length).count()) as u32;
    if paragraph.char_count == last + slots * 8 + 1 {
        Some(true)
    } else if paragraph.char_count == last + 1 + slots * 8 + 1 {
        Some(false)
    } else {
        None
    }
}

/// Where the edit box sees each control of `paragraph`: as the core reads them, but a 쪽 번호
/// ending the paragraph stands at its own place-holding blank (the last letter), as one in the
/// middle does (engine patch `-zzzzw`'s `slot_positions`). Hangul 2024 saves a 머리말's 쪽 번호
/// with no letter after it (12-19: HWP 0x12 and its eight units, HWPX `hp:autoNum` alone), and
/// the core gives every 자동 번호 a blank as its place, so a blank ending the paragraph with a 쪽
/// 번호 first after it is that one's own.
fn story_positions(paragraph: &Paragraph) -> Vec<usize> {
    let mut positions = paragraph.control_text_positions();
    let length = paragraph.text.chars().count();
    if length > 0 && paragraph.char_offsets.len() == length && paragraph.text.ends_with(' ') {
        if let Some(index) = positions.iter().position(|&position| position == length) {
            // A 새 번호 only when the stream gives the blank its eight units (engine `-zzzzzj`).
            if matches!(paragraph.controls[index], Control::AutoNumber(_)) || trailing_new_number_owns_blank(paragraph) == Some(true) {
                positions[index] -= 1;
            }
        }
    }
    positions
}

/// Whether control `index` is a number whose eight units are the place-holding blank at its
/// place (`positions` from [`story_positions`]) rather than a slot of the gap there.
fn owns_placeholder(paragraph: &Paragraph, positions: &[usize], index: usize) -> bool {
    let Some(&at) = positions.get(index) else { return false };
    if !matches!(paragraph.controls.get(index), Some(Control::AutoNumber(_) | Control::NewNumber(_)))
        || paragraph.text.chars().nth(at) != Some(' ')
    {
        return false;
    }
    match (paragraph.char_offsets.get(at), paragraph.char_offsets.get(at + 1)) {
        (Some(&here), Some(&next)) => next >= here + 8 && (next - here) % 8 == 0,
        // The last letter: only a 쪽 번호 moved there by `story_positions` owns it.
        (Some(_), None) => paragraph.control_text_positions().get(index) == Some(&(at + 1)),
        _ => false,
    }
}

/// One step of a story paragraph as its edit box reads it: a letter (its text scalar; a 쪽 번호's
/// own place-holding blank is not shown), a control (its index and what the box shows for it:
/// a mark, [`crate::CONTROL_MARK`], or nothing for a 각주/미주's number) or the end of a field
/// (shown as [`crate::CONTROL_MARK`] too, so text goes in on either side of it).
#[derive(Clone, Copy, PartialEq)]
enum Token {
    Letter { scalar: usize, ch: char, shown: bool },
    Control { index: usize, shown: Option<char>, movable: bool },
    End,
}

/// The steps of `paragraph` in stream order: before each letter the ends of the fields closing
/// there and then the controls standing in front of it (an empty field's end right after its
/// start), and after the last letter the same at the end.
fn tokens(paragraph: &Paragraph, note: bool) -> Vec<Token> {
    let positions = story_positions(paragraph);
    let numbered = note && leading_note_number(paragraph);
    let chars: Vec<char> = paragraph.text.chars().collect();
    let control = |index: usize| {
        let item = &paragraph.controls[index];
        match mark_of(item) {
            Some(mark) => Token::Control { index, shown: Some(mark), movable: true },
            None if index == 0 && numbered => Token::Control { index, shown: None, movable: false },
            None => Token::Control { index, shown: Some(crate::CONTROL_MARK), movable: false },
        }
    };
    // A 쪽 번호 (자동 번호) the box shows as a mark keeps a blank in the text as its place: the box
    // does not show it, and nothing is typed into it.
    let placeholder = |scalar: usize| {
        (0..paragraph.controls.len()).any(|index| {
            positions[index] == scalar && !(index == 0 && numbered) && owns_placeholder(paragraph, &positions, index)
        })
    };
    // The ends of fields begun in an earlier paragraph come first in their gap, then those of
    // fields begun here (engine patch `-zzzzzj`); the box shows each as a mark.
    let ends = |scalar: usize| {
        paragraph.orphan_field_ends.iter().filter(|end| end.char_idx == scalar).count()
            + paragraph.field_ranges.iter().filter(|range| range.end_char_idx == scalar && range.start_char_idx != scalar).count()
    };
    let empty_field = |index: usize| {
        paragraph.field_ranges.iter().any(|range| range.control_idx == index && range.start_char_idx == range.end_char_idx)
    };
    let mut out = Vec::with_capacity(chars.len() + positions.len() + 2 * paragraph.field_ranges.len());
    let mut next = 0;
    for scalar in 0..=chars.len() {
        out.extend(std::iter::repeat(Token::End).take(ends(scalar)));
        while positions.get(next).is_some_and(|&position| position <= scalar) {
            out.push(control(next));
            if empty_field(next) {
                out.push(Token::End);
            }
            next += 1;
        }
        if let Some(&ch) = chars.get(scalar) {
            out.push(Token::Letter { scalar, ch, shown: !placeholder(scalar) });
        }
    }
    out
}

fn shown_text(tokens: &[Token]) -> String {
    tokens.iter().filter_map(|token| match *token {
        Token::Letter { ch, shown: true, .. } => Some(ch),
        Token::Control { shown, .. } => shown,
        Token::Letter { .. } => None,
        Token::End => Some(crate::CONTROL_MARK),
    }).collect()
}

/// Where column `column` (in the shown characters) of a line whose steps are `steps` falls: the
/// text scalar there, how many controls that are no marks stand before it (a note's number
/// counted) and how many field ends at that scalar. Hidden steps right at the column go before
/// it, so the place after a 쪽 번호's mark is past its blank and a note's first place past its
/// number.
fn box_place(steps: &[Token], column: usize) -> (usize, usize, usize) {
    let (mut shown, mut letters, mut controls, mut ends) = (0, 0, 0, 0);
    for step in steps {
        let visible = match *step {
            Token::Letter { shown, .. } => shown,
            Token::Control { shown, .. } => shown.is_some(),
            Token::End => true,
        };
        if visible && shown == column {
            break;
        }
        match *step {
            Token::Letter { .. } => {
                letters += 1;
                ends = 0;
            }
            Token::Control { movable: true, .. } => {}
            Token::Control { .. } => controls += 1,
            Token::End => ends += 1,
        }
        shown += usize::from(visible);
    }
    (letters, controls, ends)
}

/// A paragraph of a 머리말/꼬리말 or note of several that the edit box shows as it is: no control
/// (past a 각주/미주's number when `note`) and nothing the caret could not pass.
fn plain_line(paragraph: &Paragraph, note: bool) -> bool {
    let skip = usize::from(note && leading_note_number(paragraph));
    paragraph.controls.len() == skip
        && !super::has_unmapped_annotations(paragraph)
        && !paragraph.text.chars().any(|ch| ch.is_control() && ch != '\t')
}

/// Paragraph `index` of the story `target` belongs to.
fn story_line(target: StoryParagraph, index: usize) -> StoryParagraph {
    match target {
        StoryParagraph::HeaderFooter { owner, .. } => StoryParagraph::HeaderFooter { owner, paragraph: index },
        StoryParagraph::Note(note) => StoryParagraph::Note(crate::BodyNoteAddress { paragraph: index, ..note }),
        StoryParagraph::TextBox { owner, .. } => StoryParagraph::TextBox { owner, paragraph: index },
        StoryParagraph::Cell(cell) => StoryParagraph::Cell(crate::CellParagraph { paragraph: index, ..cell }),
    }
}

/// The paragraphs the edit box of `target` shows: every paragraph of a 머리말/꼬리말 or note
/// named by its first one, else `target` alone. A later paragraph of a 머리말/꼬리말 or note of
/// several is no box of its own. A text box or table cell of several paragraphs named by its
/// first shows them all as well (engine patch `-zzzzzj`: Enter there splits a paragraph as in a
/// 머리말); a later paragraph of one stays a box of its own, as before.
fn story_lines(core: &DocumentCore, target: StoryParagraph) -> Result<Vec<StoryParagraph>, EditDocumentError> {
    let first = match target {
        StoryParagraph::HeaderFooter { paragraph, .. } | StoryParagraph::TextBox { paragraph, .. } => paragraph,
        StoryParagraph::Note(note) => note.paragraph,
        StoryParagraph::Cell(cell) => cell.paragraph,
    };
    resolve(core, target)?;
    let several = resolve(core, story_line(target, 1)).is_ok();
    if !several {
        return Ok(vec![target]);
    }
    if first != 0 {
        return match target {
            StoryParagraph::TextBox { .. } | StoryParagraph::Cell(_) => Ok(vec![target]),
            _ => Err(EditDocumentError::UnsupportedContent),
        };
    }
    Ok((0..).map_while(|index| Some(story_line(target, index)).filter(|line| resolve(core, *line).is_ok())).collect())
}

/// What the edit box changed in one paragraph: its marked controls taken out (index, control),
/// the text changes (text scalar, letters taken, text put in, how many controls that are no
/// marks stand before it in the box, and how many field ends at that scalar), and the controls put
/// back (control, text scalar, controls that are no marks before it).
struct LineEdit {
    target: StoryParagraph,
    address: Address,
    story: Story,
    found: Vec<(usize, Control)>,
    edits: Vec<(usize, usize, String, usize, usize)>,
    kept: Vec<(Control, usize, usize)>,
    numbered: bool,
}

/// Where each stretch of a line between two fixed 조판 부호 ([`crate::CONTROL_MARK`]: a control or
/// a field's end) starts: its first text scalar, the controls that are no marks before it, and the
/// field ends at that scalar before it.
fn stretch_starts(steps: &[Token]) -> Vec<(usize, usize, usize)> {
    let mut starts: Vec<Option<(usize, usize, usize)>> = vec![None];
    let (mut letters, mut controls, mut ends) = (0, 0, 0);
    for step in steps {
        let last = starts.len() - 1;
        match *step {
            Token::Letter { shown: false, .. } => {
                letters += 1;
                ends = 0;
            }
            Token::Letter { .. } => {
                starts[last].get_or_insert((letters, controls, ends));
                letters += 1;
                ends = 0;
            }
            Token::Control { shown: None, .. } => controls += 1,
            Token::Control { movable: true, .. } => {
                starts[last].get_or_insert((letters, controls, ends));
            }
            Token::Control { .. } => {
                starts[last].get_or_insert((letters, controls, ends));
                controls += 1;
                starts.push(None);
            }
            Token::End => {
                starts[last].get_or_insert((letters, controls, ends));
                ends += 1;
                starts.push(None);
            }
        }
    }
    let last = starts.len() - 1;
    starts[last].get_or_insert((letters, controls, ends));
    starts.into_iter().map(|start| start.unwrap_or((letters, controls, ends))).collect()
}

/// How the paragraph `paragraph` (shown as `original`) becomes `edited` in the edit box, or
/// `None` when nothing changed. Marks cannot be typed or moved, other 조판 부호
/// ([`crate::CONTROL_MARK`]) cannot be typed or taken out, and a note's text before its number
/// cannot change. Between each two 조판 부호 the text changes on its own, so text typed on one
/// side of one stays on that side: right before a field's end it goes into the field.
fn line_edit(
    target: StoryParagraph, address: Address, story: Story, paragraph: &Paragraph, note: bool, original: &str, edited: &str,
) -> Result<Option<LineEdit>, EditDocumentError> {
    use EditDocumentError::{InvalidRange, UnsupportedContent};
    if original == edited {
        return Ok(None);
    }
    if edited.chars().any(|ch| ch.is_control() && ch != '\t') {
        return Err(UnsupportedContent);
    }
    let steps = tokens(paragraph, note);
    if shown_text(&steps) != original {
        return Err(InvalidRange);
    }
    let is_mark = |ch: &char| *ch == crate::OVERLAP_MARK || *ch == crate::HIDDEN_COMMENT_MARK;
    let fixed = |ch: &char| *ch == crate::CONTROL_MARK;
    let old: Vec<char> = original.chars().collect();
    let new: Vec<char> = edited.chars().collect();
    let plain = |chars: &[char]| chars.iter().filter(|&ch| !is_mark(ch)).count();
    let marks = |chars: &[char]| chars.iter().copied().filter(is_mark).collect::<Vec<char>>();
    if old.iter().filter(|ch| fixed(ch)).count() != new.iter().filter(|ch| fixed(ch)).count() {
        return Err(InvalidRange);
    }
    let numbered = note && leading_note_number(paragraph);
    // The marked controls in order: their index and the control itself.
    let found: Vec<(usize, Control)> = paragraph.controls.iter().enumerate()
        .filter(|(_, control)| mark_of(control).is_some())
        .map(|(index, control)| (index, control.clone()))
        .collect();
    let starts = stretch_starts(&steps);
    let mut edits: Vec<(usize, usize, String, usize, usize)> = Vec::new();
    let mut kept: Vec<(Control, usize, usize)> = Vec::new();
    let mut found_at = 0;
    // How far the letters of a later stretch moved.
    let mut moved: isize = 0;
    for (stretch, (was, now)) in old.split(fixed).zip(new.split(fixed)).enumerate() {
        let (base, before, ends) = *starts.get(stretch).ok_or(InvalidRange)?;
        // Field ends at the scalar count only at the stretch's own start.
        let ends_at = |scalar: usize| if scalar == base { ends } else { 0 };
        let in_stretch = marks(was).len();
        let controls = &found[found_at..found_at + in_stretch];
        found_at += in_stretch;
        let mut stays: Vec<Control> = Vec::new();
        if marks(was) == marks(now) {
            // Every control stays: the text between each two changes on its own, so typing on
            // both sides of one keeps it between.
            stays.extend(controls.iter().map(|(_, control)| control.clone()));
            let mut at = 0;
            for (part, piece) in was.split(is_mark).zip(now.split(is_mark)) {
                let prefix = part.iter().zip(piece).take_while(|(a, b)| a == b).count();
                let suffix = part[prefix..].iter().rev().zip(piece[prefix..].iter().rev()).take_while(|(a, b)| a == b).count();
                // Typed on both ends of the letters (a field's text kept between): two edits, so
                // the letters and the field around them stay.
                let inside = (!part.is_empty() && prefix == 0 && suffix == 0)
                    .then(|| piece.windows(part.len()).position(|window| window == part))
                    .flatten();
                if let Some(at_piece) = inside {
                    let (front, back) = (base + at, base + at + part.len());
                    edits.push((front, 0, piece[..at_piece].iter().collect(), before, ends_at(front)));
                    edits.push((back, 0, piece[at_piece + part.len()..].iter().collect(), before, ends_at(back)));
                } else if prefix < part.len() || prefix < piece.len() {
                    let start = base + at + prefix;
                    edits.push((start, part.len() - prefix - suffix, piece[prefix..piece.len() - suffix].iter().collect(), before, ends_at(start)));
                }
                at += part.len();
            }
        } else {
            // Marks were taken out: one changed stretch, whose marks take their controls away.
            let prefix = was.iter().zip(now).take_while(|(a, b)| a == b).count();
            let suffix = was[prefix..].iter().rev().zip(now[prefix..].iter().rev()).take_while(|(a, b)| a == b).count();
            let inserted: String = now[prefix..now.len() - suffix].iter().collect();
            if inserted.chars().any(|ch| is_mark(&ch)) {
                return Err(InvalidRange);
            }
            let mut index = 0;
            for (at, ch) in was.iter().enumerate() {
                if is_mark(ch) {
                    if at < prefix || at >= was.len() - suffix {
                        stays.push(controls[index].1.clone());
                    }
                    index += 1;
                }
            }
            let start = base + plain(&was[..prefix]);
            edits.push((start, plain(&was[prefix..was.len() - suffix]), inserted, before, ends_at(start)));
        }
        // Where each kept one stands in the edited text: the letters before its mark.
        let places: Vec<usize> = now.iter().enumerate().filter(|&(_, ch)| is_mark(ch)).map(|(at, _)| plain(&now[..at])).collect();
        if places.len() != stays.len() || !stays.iter().map(mark_of).eq(marks(now).into_iter().map(Some)) {
            return Err(InvalidRange);
        }
        let new_base = base.checked_add_signed(moved).ok_or(InvalidRange)?;
        kept.extend(stays.into_iter().zip(places).map(|(control, place)| (control, new_base + place, before)));
        moved += plain(now) as isize - plain(was) as isize;
    }
    // A note's number stands before its first letter: text goes in only after it, as the
    // note box's own edits do.
    if numbered && edits.iter().any(|&(start, ..)| start == 0) {
        return Err(UnsupportedContent);
    }
    Ok(Some(LineEdit { target, address, story, found, edits, kept, numbered }))
}

/// How many of the controls that are not marks ([`mark_of`]) and come before the `fixed`-th of
/// them stand in the gap at text scalar `scalar` of `paragraph` (a number's own blank is its
/// place, not a slot of the gap).
fn fixed_before_at(paragraph: &Paragraph, scalar: usize, fixed: usize) -> usize {
    let positions = story_positions(paragraph);
    paragraph.controls.iter().zip(&positions).enumerate()
        .filter(|(_, (control, _))| mark_of(control).is_none())
        .take(fixed)
        .filter(|&(index, (_, &position))| position == scalar && !owns_placeholder(paragraph, &positions, index))
        .count()
}

/// Puts the marked control `control` (a 숨은 설명 or 글자 겹치기) back at text scalar `place` of the
/// story paragraph `target`, after the first `fixed` controls that are no marks in the box and
/// after the marks already put back there.
fn put_mark_back(core: &mut DocumentCore, target: StoryParagraph, control: Control, place: usize, fixed: usize) -> Result<(), EditDocumentError> {
    let (Address { section, parent, control: owner, cell, paragraph: row }, _, _) = resolve(core, target).map_err(failed)?;
    let index = match control {
        Control::HiddenComment(comment) => core.insert_hidden_comment_in_story_native(section, parent, owner, cell, row, place, *comment),
        Control::CharOverlap(overlap) => core.insert_char_overlap_in_story_native(section, parent, owner, cell, row, place, overlap),
        _ => return Err(EditDocumentError::EditFailed),
    }.map_err(failed)?;
    // In front of the 조판 부호 the box shows after it (the core puts it after all of them).
    let (_, _, paragraph) = resolve(core, target).map_err(failed)?;
    let positions = story_positions(paragraph);
    let gap: Vec<usize> = (0..positions.len())
        .filter(|&at| positions[at] == place && !owns_placeholder(paragraph, &positions, at))
        .collect();
    let rank = |at: usize| paragraph.controls[..at].iter().filter(|control| mark_of(control).is_none()).count();
    let want = gap.iter()
        .filter(|&&at| at != index && (mark_of(&paragraph.controls[at]).is_some() || rank(at) < fixed))
        .count();
    let to = *gap.get(want).ok_or(EditDocumentError::EditFailed)?;
    if to != index {
        core.move_story_control_in_gap_native(section, parent, owner, cell, row, index, to).map_err(failed)?;
    }
    Ok(())
}

/// Carries out one [`LineEdit`] on the core.
fn apply_line_edit(core: &mut DocumentCore, line: LineEdit) -> Result<(), EditDocumentError> {
    let Address { section, parent, control: owner, cell, paragraph: row } = line.address;
    let read = |core: &DocumentCore| resolve(core, line.target).map(|(_, _, paragraph)| paragraph.clone()).map_err(failed);
    for (index, control) in line.found.iter().rev() {
        match control {
            Control::HiddenComment(_) => core.delete_hidden_comment_in_story_native(section, parent, owner, cell, row, *index),
            _ => core.delete_char_overlap_in_story_native(section, parent, owner, cell, row, *index),
        }.map_err(failed)?;
    }
    // From the last change back, so the earlier places still hold.
    for (start, removed, inserted, fixed, ends) in line.edits.iter().rev() {
        edit_story_text(core, &line.story, line.address, *start, *removed, "")?;
        if inserted.is_empty() {
            continue;
        }
        // Beside a 조판 부호 the text goes on the side the box shows it on.
        let paragraph = read(core)?;
        let plain = paragraph.field_ranges.is_empty()
            && gap_free(&paragraph)
            && paragraph.controls.iter().enumerate().all(|(at, control)| (at == 0 && line.numbered) || mark_of(control).is_some());
        if plain {
            edit_story_text(core, &line.story, line.address, *start, 0, inserted)?;
        } else {
            let before = fixed_before_at(&paragraph, *start, *fixed);
            core.insert_text_in_story_gap_native(section, parent, owner, cell, row, *start, *ends, before, inserted).map_err(failed)?;
        }
    }
    for (control, place, fixed) in line.kept {
        put_mark_back(core, line.target, control, place, fixed)?;
    }
    Ok(())
}

/// The text of `paragraph` as its edit box shows it: [`crate::OVERLAP_MARK`] where each 글자 겹치기
/// stands, [`crate::HIDDEN_COMMENT_MARK`] where each 숨은 설명 does and [`crate::CONTROL_MARK`]
/// where each other 조판 부호 does (not a 각주/미주's own number when `note`), in control order.
fn marked_text(paragraph: &Paragraph, note: bool) -> String {
    shown_text(&tokens(paragraph, note))
}

/// Takes `count` text scalars at `start` of a story paragraph away and puts `text` there.
fn edit_story_text(
    core: &mut DocumentCore, story: &Story, address: Address, start: usize, count: usize, text: &str,
) -> Result<(), EditDocumentError> {
    let Address { section, parent, control: owner, cell, paragraph: row } = address;
    if count > 0 {
        match *story {
            Story::Cell => core.delete_text_in_cell_native(section, parent, owner, cell, row, start, count).map(drop),
            Story::HeaderFooter(header, marker) => core.delete_text_in_header_footer_native(section, header, marker, row, start, count).map(drop),
            Story::Note => core.delete_text_in_footnote_native(section, parent, owner, row, start, count).map(drop),
        }.map_err(failed)?;
    }
    if !text.is_empty() {
        match *story {
            Story::Cell => core.insert_text_in_cell_native(section, parent, owner, cell, row, start, text).map(drop),
            Story::HeaderFooter(header, marker) => core.insert_text_in_header_footer_native(section, header, marker, row, start, text).map(drop),
            Story::Note => core.insert_text_in_footnote_native(section, parent, owner, row, start, text).map(drop),
        }.map_err(failed)?;
    }
    Ok(())
}

/// The 글자 겹치기 and 숨은 설명 a nested cell edit of `count` scalars at `offset` meets: `None`
/// when the paragraph holds none, else how many stand at `offset` (before the caret). A
/// selection that holds one is refused.
pub(super) fn path_overlaps_around(paragraph: &Paragraph, offset: usize, count: usize) -> Result<Option<usize>, EditDocumentError> {
    let positions: Vec<usize> = marks(paragraph).into_iter().map(|(_, position, _)| position).collect();
    if positions.is_empty() {
        return Ok(None);
    }
    if positions.iter().any(|&position| offset < position && position < offset + count) {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok(Some(positions.iter().filter(|&&position| position == offset).count()))
}

/// After `typed` scalars went in at `offset` of a nested cell paragraph where `held` 글자 겹치기
/// or 숨은 설명 stood before the caret: those stay in front of the new text and any after the edit
/// behind it, in their order, whichever side the core left them on.
pub(super) fn settle_path_overlaps(
    core: &mut DocumentCore, address: &NestedCellAddress, offset: usize, held: usize, typed: usize,
) -> Result<(), EditDocumentError> {
    if typed == 0 {
        return Ok(());
    }
    let (paragraph, path) = super::nested_cell::resolve_with(core, address, true)?;
    let around: Vec<(usize, usize, Control)> = marks(paragraph).into_iter()
        .filter(|&(_, position, _)| position == offset || position == offset + typed)
        .map(|(index, position, control)| (index, position, control.clone()))
        .collect();
    let wanted = |order: usize| if order < held { offset } else { offset + typed };
    if around.iter().enumerate().all(|(order, &(_, position, _))| position == wanted(order)) {
        return Ok(());
    }
    let BodyParagraph { section, paragraph: parent } = address.anchor;
    for (index, _, control) in around.iter().rev() {
        match control {
            Control::HiddenComment(_) => core.delete_hidden_comment_in_cell_by_path_native(section, parent, &path, *index),
            _ => core.delete_char_overlap_in_cell_by_path_native(section, parent, &path, *index),
        }.map_err(failed)?;
    }
    for (order, (_, _, control)) in around.into_iter().enumerate() {
        match control {
            Control::HiddenComment(comment) => core.insert_hidden_comment_in_cell_by_path_native(section, parent, &path, wanted(order), *comment).map(drop),
            Control::CharOverlap(overlap) => core.insert_char_overlap_in_cell_by_path_native(section, parent, &path, wanted(order), overlap).map(drop),
            _ => return Err(EditDocumentError::EditFailed),
        }.map_err(failed)?;
    }
    Ok(())
}

/// Each 글자 겹치기 and 숨은 설명 of `paragraph`, in control order: its control index, text scalar
/// and control.
fn marks(paragraph: &Paragraph) -> Vec<(usize, usize, &Control)> {
    paragraph.controls.iter().zip(paragraph.control_text_positions()).enumerate()
        .filter(|(_, (control, _))| mark_of(control).is_some())
        .map(|(index, (control, position))| (index, position, control))
        .collect()
}

/// The 글자 겹치기 control 넣기 makes: its letters, shape, size and 모양 안에 글자 겹치기, with
/// the letter shape of the text at `start`.
fn new_overlap(paragraph: &Paragraph, start: usize, chars: &str, shape: u8, size: i8, inside: bool) -> CharOverlap {
    let mut char_shape_ids = vec![u32::MAX; 10];
    char_shape_ids[0] = paragraph.char_shape_id_at(start).unwrap_or(0);
    CharOverlap { chars: chars.chars().collect(), border_type: shape, inner_char_size: size, expansion: u8::from(inside), char_shape_ids }
}

fn overlap_data(control: &CharOverlap) -> ModifyData {
    ModifyData::CharOverlap {
        chars: control.chars.iter().collect(),
        shape: control.border_type,
        size: control.inner_char_size,
        inside: control.expansion != 0,
    }
}

/// Each 글자 겹치기 of `paragraph`: its control index, text scalar and control.
fn overlaps(paragraph: &Paragraph) -> Vec<(usize, usize, &CharOverlap)> {
    paragraph.controls.iter().zip(paragraph.control_text_positions()).enumerate()
        .filter_map(|(index, (control, position))| match control {
            Control::CharOverlap(overlap) => Some((index, position, overlap)),
            _ => None,
        })
        .collect()
}

fn byte_at(text: &str, scalar: usize) -> usize {
    text.char_indices().nth(scalar).map_or(text.len(), |(byte, _)| byte)
}

fn failed<T>(_: T) -> EditDocumentError {
    EditDocumentError::EditFailed
}

/// How many 글자 겹치기 of `paragraph` sit at text scalar `scalar`.
pub(super) fn overlaps_at(paragraph: &Paragraph, scalar: usize) -> usize {
    overlaps(paragraph).into_iter().filter(|&(_, position, _)| position == scalar).count()
}

/// After text was typed at text scalar `start` of a cell paragraph where `held` 글자 겹치기 sat,
/// puts back in front of the typed text those the core carried behind it (at a paragraph's end
/// it leaves the controls after the text); the caret there was after them, as in the body.
pub(super) fn hold_cell_overlaps(
    core: &mut DocumentCore, (section, parent, control, cell, row): (usize, usize, usize, usize, usize), start: usize, held: usize,
    target: crate::CellParagraph,
) -> Result<(), EditDocumentError> {
    fn read(core: &DocumentCore, target: crate::CellParagraph) -> Option<&Paragraph> {
        super::resolve_typing_cell_paragraph(core, target).ok().map(|resolved| resolved.paragraph)
    }
    for _ in 0..held {
        let paragraph = read(core, target).ok_or(EditDocumentError::EditFailed)?;
        if overlaps_at(paragraph, start) >= held {
            return Ok(());
        }
        let (index, _, moved) = overlaps(paragraph).into_iter().find(|&(_, position, _)| position > start).ok_or(EditDocumentError::EditFailed)?;
        let moved = moved.clone();
        core.delete_char_overlap_in_story_native(section, parent, control, cell, row, index).map_err(failed)?;
        core.insert_char_overlap_in_story_native(section, parent, control, cell, row, start, moved).map_err(failed)?;
    }
    let paragraph = read(core, target).ok_or(EditDocumentError::EditFailed)?;
    (overlaps_at(paragraph, start) >= held).then_some(()).ok_or(EditDocumentError::EditFailed)
}

/// The box text of [`EngineDocument::story_overlap_text`] read from `core`.
fn story_marked_text(core: &DocumentCore, target: StoryParagraph) -> Result<String, EditDocumentError> {
    let lines = story_lines(core, target)?;
    let mut marked = Vec::with_capacity(lines.len());
    let mut any = false;
    for (index, line) in lines.iter().enumerate() {
        let (_, _, paragraph) = resolve(core, *line)?;
        let note = matches!(target, StoryParagraph::Note(_)) && index == 0;
        if paragraph.text.contains([crate::OVERLAP_MARK, crate::HIDDEN_COMMENT_MARK, crate::CONTROL_MARK])
            || lines.len() > 1 && paragraph.text.contains('\n')
        {
            return Err(EditDocumentError::UnsupportedContent);
        }
        if marked_only(paragraph, note) {
            any = true;
        } else if lines.len() == 1 || !(plain_line(paragraph, note) || shown_in_box(paragraph, note)) {
            return Err(EditDocumentError::UnsupportedContent);
        }
        marked.push(marked_text(paragraph, note));
    }
    if !any {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok(marked.join("\n"))
}

/// Takes `count` letters at `start` of the story paragraph `story` away.
fn cut(core: &mut DocumentCore, story: StoryParagraph, start: usize, count: usize) -> Result<(), EditDocumentError> {
    if count == 0 {
        return Ok(());
    }
    let (address, kind, _) = resolve(core, story).map_err(failed)?;
    edit_story_text(core, &kind, address, start, count, "")
}

/// Puts `text` in at letter `at` of the story paragraph `story`, behind the first `ends` field
/// ends and `before` controls of the gap there (engine patch `-zzzzw`).
fn put_in(core: &mut DocumentCore, story: StoryParagraph, at: usize, ends: usize, before: usize, text: &str) -> Result<(), EditDocumentError> {
    if text.is_empty() {
        return Ok(());
    }
    let (address, kind, paragraph) = resolve(core, story).map_err(failed)?;
    if paragraph.controls.is_empty() && paragraph.field_ranges.is_empty() && gap_free(paragraph) {
        return edit_story_text(core, &kind, address, at, 0, text);
    }
    let Address { section, parent, control, cell, paragraph: row } = address;
    core.insert_text_in_story_gap_native(section, parent, control, cell, row, at, ends, before, text).map(drop).map_err(failed)
}

/// No hidden slot but the controls' in the paragraph's stream: no 차례 표식 and no end of a field
/// begun in an earlier paragraph. Text typed into a paragraph holding one goes in by the engine's
/// gap edit (patch `-zzzzzj`), which keeps them on the side the box shows.
fn gap_free(paragraph: &Paragraph) -> bool {
    paragraph.title_marks.is_empty() && paragraph.orphan_field_ends.is_empty()
}

/// Splits the story paragraph `story` at letter `at` (Enter): the first `ends` field ends and
/// `before` controls of the gap there stay in the first paragraph (engine patch `-zzzzw`; the
/// core's split keeps most 조판 부호 in the first whatever their place). A field the break falls
/// in goes on in the new paragraph, as Hangul 2024 splits a 누름틀 with Enter (patch `-zzzzzj`).
/// Table cells and text boxes split as 머리말/꼬리말 and notes do (`-zzzzzj`).
fn split(core: &mut DocumentCore, story: StoryParagraph, at: usize, ends: usize, before: usize) -> Result<(), EditDocumentError> {
    let (Address { section, parent, control, cell, paragraph: row }, kind, _) = resolve(core, story).map_err(failed)?;
    match kind {
        Story::Cell => core.split_cell_story_paragraph_at_gap_native(section, parent, control, cell, row, at, ends, before),
        _ => core.split_story_paragraph_at_gap_native(section, parent, control, row, at, ends, before),
    }.map_err(failed)
}

/// Joins the story paragraph `story` onto the one before it.
fn join_next(core: &mut DocumentCore, story: StoryParagraph) -> Result<(), EditDocumentError> {
    let (Address { section, parent, control, cell, paragraph: row }, kind, _) = resolve(core, story).map_err(failed)?;
    match kind {
        Story::Cell => core.merge_cell_story_paragraph_at_gap_native(section, parent, control, cell, row),
        _ => core.merge_story_paragraph_at_gap_native(section, parent, control, row),
    }.map(drop).map_err(failed)
}

impl EngineDocument {
    /// Each 글자 겹치기 of the story paragraph `target`, in control order: the byte the caret
    /// stands at right after it, and what the dialog shows for it.
    pub(crate) fn story_char_overlaps(&self, target: StoryParagraph) -> Vec<(usize, ModifyData)> {
        let Ok((_, _, paragraph)) = resolve(&self.core, target) else { return Vec::new() };
        overlaps(paragraph).into_iter().map(|(_, position, overlap)| (byte_at(&paragraph.text, position), overlap_data(overlap))).collect()
    }

    /// 글자 겹치기's 넣기 in a story paragraph, in place of the text in `bytes` (the caret or the
    /// selection), as one edit. Gives the caret byte, right after the control.
    pub(crate) fn insert_story_char_overlap(
        &mut self, target: StoryParagraph, bytes: std::ops::Range<usize>, chars: &str, shape: u8, size: i8, inside: bool,
    ) -> Result<usize, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        if !super::char_overlap::valid_overlap(chars, shape) || bytes.start > bytes.end {
            return Err(InvalidRange);
        }
        let (address, story, paragraph) = resolve(&self.core, target)?;
        let start = paragraph.text.get(..bytes.start).ok_or(InvalidRange)?.chars().count();
        let count = paragraph.text.get(bytes.clone()).ok_or(InvalidRange)?.chars().count();
        // A selection holding a control's slot is refused; the control would be lost with it.
        if paragraph.control_text_positions().iter().any(|&slot| start < slot && slot < start + count) {
            return Err(UnsupportedContent);
        }
        let expected = {
            let mut text = paragraph.text.clone();
            text.replace_range(bytes.clone(), "");
            text
        };
        let mut char_shape_ids = vec![u32::MAX; 10];
        char_shape_ids[0] = paragraph.char_shape_id_at(start).unwrap_or(0);
        let control = CharOverlap {
            chars: chars.chars().collect(), border_type: shape, inner_char_size: size, expansion: u8::from(inside), char_shape_ids,
        };
        let before = overlaps(paragraph).len();
        let Address { section, parent, control: owner, cell, paragraph: index } = address;
        self.atomic_edit(|core| {
            if count > 0 {
                match story {
                    Story::Cell => core.delete_text_in_cell_native(section, parent, owner, cell, index, start, count).map(drop),
                    Story::HeaderFooter(header, marker) => core.delete_text_in_header_footer_native(section, header, marker, index, start, count).map(drop),
                    Story::Note => core.delete_text_in_footnote_native(section, parent, owner, index, start, count).map(drop),
                }.map_err(failed)?;
            }
            core.insert_char_overlap_in_story_native(section, parent, owner, cell, index, start, control).map_err(failed)?;
            let (_, _, paragraph) = resolve(core, target).map_err(failed)?;
            let placed = overlaps(paragraph);
            (paragraph.text == expected && placed.len() == before + 1 && placed.iter().any(|&(_, position, _)| position == start))
                .then_some(()).ok_or(EditFailed)
        })?;
        Ok(bytes.start)
    }

    /// Typing with the caret on the front side of the 글자 겹치기 at caret byte `at` of a story
    /// paragraph (Hangul 2024, 12-16: X typed there in 앞⑫뒤 gives 앞X⑫뒤 and the caret stays in
    /// front of the 글자 겹치기), as one edit. Gives the caret byte, after the typed text.
    pub(crate) fn type_before_story_char_overlap(
        &mut self, target: StoryParagraph, at: usize, text: &str,
    ) -> Result<usize, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange};
        let (address, story, paragraph) = resolve(&self.core, target)?;
        let start = paragraph.text.get(..at).ok_or(InvalidRange)?.chars().count();
        let held = overlaps_at(paragraph, start);
        if held == 0 || text.is_empty() || text.chars().any(char::is_control) {
            return Err(InvalidRange);
        }
        let expected = {
            let mut changed = paragraph.text.clone();
            changed.insert_str(at, text);
            changed
        };
        let end = start + text.chars().count();
        let Address { section, parent, control: owner, cell, paragraph: row } = address;
        self.atomic_edit(|core| {
            match story {
                Story::Cell => core.insert_text_in_cell_native(section, parent, owner, cell, row, start, text).map(drop),
                Story::HeaderFooter(header, marker) => core.insert_text_in_header_footer_native(section, header, marker, row, start, text).map(drop),
                Story::Note => core.insert_text_in_footnote_native(section, parent, owner, row, start, text).map(drop),
            }.map_err(failed)?;
            // Those left in front of the typed text go behind it, in their order.
            for _ in 0..held {
                let (_, _, paragraph) = resolve(core, target).map_err(failed)?;
                let Some((index, _, moved)) = overlaps(paragraph).into_iter().find(|&(_, position, _)| position == start) else { break };
                let moved = moved.clone();
                core.delete_char_overlap_in_story_native(section, parent, owner, cell, row, index).map_err(failed)?;
                core.insert_char_overlap_in_story_native(section, parent, owner, cell, row, end, moved).map_err(failed)?;
            }
            let (_, _, paragraph) = resolve(core, target).map_err(failed)?;
            (paragraph.text == expected && overlaps_at(paragraph, end) >= held).then_some(()).ok_or(EditFailed)
        })?;
        Ok(at + text.len())
    }

    /// 고치기 (`Some`) or removal (`None`, Backspace right after it) of the 글자 겹치기 right before
    /// the caret byte `at` of a story paragraph, as one edit; the text stays.
    pub(crate) fn change_story_char_overlap(
        &mut self, target: StoryParagraph, at: usize, change: Option<(&str, u8, i8, bool)>,
    ) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange};
        let (address, _, paragraph) = resolve(&self.core, target)?;
        let scalar = paragraph.text.get(..at).ok_or(InvalidRange)?.chars().count();
        let found = overlaps(paragraph);
        // The caret is after every 글자 겹치기 at its position, so the last one is meant.
        let (index, _, old) = *found.iter().rev().find(|&&(_, position, _)| position == scalar).ok_or(InvalidRange)?;
        let text = paragraph.text.clone();
        let Address { section, parent, control: owner, cell, paragraph: row } = address;
        let replacement = match change {
            Some((chars, shape, size, inside)) => {
                if !super::char_overlap::valid_overlap(chars, shape) {
                    return Err(InvalidRange);
                }
                let mut control = old.clone();
                control.chars = chars.chars().collect();
                control.border_type = shape;
                control.inner_char_size = size;
                control.expansion = u8::from(inside);
                if overlap_data(&control) == overlap_data(old) {
                    return Ok(());
                }
                Some(control)
            }
            None => None,
        };
        let expected = found.len() - usize::from(replacement.is_none());
        self.atomic_edit(|core| {
            match replacement {
                Some(control) => core.set_char_overlap_in_story_native(section, parent, owner, cell, row, index, control),
                None => core.delete_char_overlap_in_story_native(section, parent, owner, cell, row, index),
            }.map_err(failed)?;
            let (_, _, paragraph) = resolve(core, target).map_err(failed)?;
            (paragraph.text == text && overlaps(paragraph).len() == expected).then_some(()).ok_or(EditFailed)
        })
    }

    /// The text of a story paragraph's own letters, without its controls.
    pub(crate) fn story_paragraph_text(&self, target: StoryParagraph) -> Result<&str, EditDocumentError> {
        resolve(&self.core, target).map(|(_, _, paragraph)| paragraph.text.as_str())
    }

    /// The text of a story paragraph holding 글자 겹치기 or 숨은 설명 and no other control (a
    /// 각주/미주 keeps its number in front), with [`crate::OVERLAP_MARK`] where each 글자 겹치기
    /// stands and [`crate::HIDDEN_COMMENT_MARK`] where each 숨은 설명 does, for Jueony's edit box
    /// (Hangul 2024 edits such a 머리말/꼬리말 or note on the page with the caret on each side of
    /// every one, 12-17). A 머리말/꼬리말 or note must be a single paragraph, as the box holds one.
    ///
    /// A 머리말/꼬리말 or note of several paragraphs, named by its first one, shows them all, one
    /// line each (joined by `\n`), when any holds a mark and each holds only marks or plain text
    /// (Hangul 2024 edits such a header with the caret on each side of every comment, 12-18).
    pub(crate) fn story_overlap_text(&self, target: StoryParagraph) -> Result<String, EditDocumentError> {
        story_marked_text(&self.core, target)
    }

    /// [`Self::replace_story_overlap_text`] when the box gives back another number of lines: the
    /// marks and other 조판 부호 stay as they are, and between each two the changed stretch's line
    /// breaks taken out join paragraphs and its line breaks typed split one (Hangul 2024, 12-18:
    /// Enter right after a 머리말's 숨은 설명 splits the paragraph there and the comment stays at
    /// the end of the first). A 조판 부호 ([`crate::CONTROL_MARK`]: a 쪽 번호, 날짜 코드 or 누름틀,
    /// or a field's end) stays on the side of the break the box shows it on (12-19). A break
    /// inside a field, between two field ends at one letter too, makes the field go on into the
    /// next paragraph, and joining the lines again closes it there (Hangul 2024, 12-19: Enter
    /// inside a 누름틀 splits the paragraph and the field spans both; engine patch `-zzzzzj`). Text
    /// boxes and table cells of several paragraphs split and join the same way. The marks keep
    /// their order and the letters around them, as one edit.
    fn replace_story_line_count(
        &mut self, target: StoryParagraph, lines: &[StoryParagraph], original: &str, edited: &str,
    ) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let is_mark = |ch: &char| *ch == crate::OVERLAP_MARK || *ch == crate::HIDDEN_COMMENT_MARK;
        let separator = |ch: &char| is_mark(ch) || *ch == crate::CONTROL_MARK;
        let old: Vec<char> = original.chars().collect();
        let new: Vec<char> = edited.chars().collect();
        let marks = |chars: &[char]| chars.iter().copied().filter(is_mark).collect::<Vec<char>>();
        if marks(&new).len() > marks(&old).len() {
            return Err(InvalidRange);
        }
        if marks(&old) != marks(&new) || new.iter().any(|ch| ch.is_control() && *ch != '\t' && *ch != '\n') {
            return Err(UnsupportedContent);
        }
        let separators = |chars: &[char]| chars.iter().copied().filter(separator).collect::<Vec<char>>();
        if separators(&old) != separators(&new) {
            return Err(InvalidRange);
        }
        let first_story = *lines.first().ok_or(InvalidRange)?;
        // A later paragraph of a text box or cell is a box of its own: its line count stays.
        if lines.len() == 1 && first_story != story_line(first_story, 0) {
            return Err(UnsupportedContent);
        }
        let line_story = move |index: usize| -> StoryParagraph { story_line(first_story, index) };
        let note = matches!(target, StoryParagraph::Note(_));
        // Every line's steps as the box read them.
        let mut steps: Vec<Vec<Token>> = Vec::with_capacity(lines.len());
        for (index, line) in lines.iter().enumerate() {
            let (_, _, paragraph) = resolve(&self.core, *line)?;
            steps.push(tokens(paragraph, note && index == 0));
        }
        // A place of the box's text: its line, and there the text scalar, the controls that are
        // no marks before it and the field ends at that scalar before it.
        let place = |chars: &[char], at: usize| -> Result<(usize, usize, usize, usize), EditDocumentError> {
            let line = chars[..at].iter().filter(|&&ch| ch == '\n').count();
            let start = chars[..at].iter().rposition(|&ch| ch == '\n').map_or(0, |index| index + 1);
            let (scalar, before, ends) = box_place(steps.get(line).ok_or(InvalidRange)?, at - start);
            Ok((line, scalar, before, ends))
        };
        // Between each two separators one changed stretch: its start and end in the original and
        // the text put in, line breaks and all.
        type Place = (usize, usize, usize, usize);
        let mut stretches: Vec<(Place, Place, String)> = Vec::new();
        let mut base = 0;
        for (was, now) in old.split(separator).zip(new.split(separator)) {
            let prefix = was.iter().zip(now).take_while(|(a, b)| a == b).count();
            let suffix = was[prefix..].iter().rev().zip(now[prefix..].iter().rev()).take_while(|(a, b)| a == b).count();
            if prefix < was.len() - suffix || prefix < now.len() - suffix {
                let (start, end) = (base + prefix, base + was.len() - suffix);
                stretches.push((place(&old, start)?, place(&old, end)?, now[prefix..now.len() - suffix].iter().collect()));
            }
            base += was.len() + 1;
        }
        // Nothing goes in or out before a note's number.
        let had_number = note && resolve(&self.core, line_story(0)).is_ok_and(|(_, _, paragraph)| leading_note_number(paragraph));
        if had_number && stretches.iter().any(|&((line, from, ..), _, _)| line == 0 && from == 0) {
            return Err(UnsupportedContent);
        }
        // Every line's marked controls, in order, and where the box puts them now: (line, column
        // among the characters that are no marks).
        let mut held: Vec<Vec<(usize, Control)>> = Vec::with_capacity(lines.len());
        for line in lines {
            let (_, _, paragraph) = resolve(&self.core, *line)?;
            held.push(paragraph.controls.iter().enumerate()
                .filter(|(_, control)| mark_of(control).is_some())
                .map(|(at, control)| (at, control.clone()))
                .collect());
        }
        let wanted: Vec<(usize, usize)> = new.iter().enumerate().filter(|&(_, ch)| is_mark(ch)).map(|(at, _)| {
            let line = new[..at].iter().filter(|&&ch| ch == '\n').count();
            let start = new[..at].iter().rposition(|&ch| ch == '\n').map_or(0, |index| index + 1);
            (line, new[start..at].iter().filter(|&ch| !is_mark(ch)).count())
        }).collect();
        let kept: Vec<Control> = held.iter().flatten().map(|(_, control)| control.clone()).collect();
        if kept.len() != wanted.len() || !kept.iter().map(mark_of).eq(marks(&new).into_iter().map(Some)) {
            return Err(InvalidRange);
        }
        self.atomic_edit(|core| {
            // The marks out first, so the letters move on their own.
            for (index, found) in held.iter().enumerate() {
                let (Address { section, parent, control: owner, cell, paragraph: row }, _, _) = resolve(core, line_story(index)).map_err(failed)?;
                for (at, control) in found.iter().rev() {
                    match control {
                        Control::HiddenComment(_) => core.delete_hidden_comment_in_story_native(section, parent, owner, cell, row, *at),
                        _ => core.delete_char_overlap_in_story_native(section, parent, owner, cell, row, *at),
                    }.map_err(failed)?;
                }
            }
            let length = |core: &DocumentCore, index: usize| resolve(core, line_story(index)).map(|(_, _, paragraph)| paragraph.text.chars().count());
            // From the last stretch back, so the places before it still hold.
            for ((first, from, fixed, ends), (last, to, ..), inserted) in stretches.iter().rev() {
                let (first, from, fixed, ends, last, to) = (*first, *from, *fixed, *ends, *last, *to);
                // Taken out: the end of the first line, whole lines between, the start of the
                // last; then the lines it spanned join the first.
                if first == last {
                    cut(core, line_story(first), from, to - from)?;
                } else {
                    cut(core, line_story(last), 0, to)?;
                    for index in first + 1..last {
                        let all = length(core, index)?;
                        cut(core, line_story(index), 0, all)?;
                    }
                    let all = length(core, first)?;
                    cut(core, line_story(first), from, all - from)?;
                    for _ in first..last {
                        join_next(core, line_story(first + 1))?;
                    }
                }
                // Put in, a line break splitting the paragraph where it stands: the 조판 부호
                // before the stretch stay in front of it, those after it go behind it.
                let mut at = from;
                let mut gap = (ends, fixed);
                for (order, piece) in inserted.split('\n').enumerate() {
                    let index = first + order;
                    if order > 0 {
                        let story = line_story(index - 1);
                        let (_, _, paragraph) = resolve(core, story).map_err(failed)?;
                        let before = fixed_before_at(paragraph, at, gap.1);
                        split(core, story, at, gap.0, before)?;
                        at = 0;
                        gap = (0, 0);
                    }
                    if !piece.is_empty() {
                        let story = line_story(index);
                        let (_, _, paragraph) = resolve(core, story).map_err(failed)?;
                        let before = fixed_before_at(paragraph, at, gap.1);
                        put_in(core, story, at, gap.0, before, piece)?;
                        at += piece.chars().count();
                        // Right after the text no field ends nor controls stand before the place.
                        gap = (0, 0);
                    }
                }
            }
            // The marks back where the box shows them.
            let mut now_steps: Vec<Vec<Token>> = Vec::new();
            for index in 0.. {
                let Ok((_, _, paragraph)) = resolve(core, line_story(index)) else { break };
                now_steps.push(tokens(paragraph, note && index == 0));
            }
            for (control, (index, column)) in kept.into_iter().zip(wanted) {
                let (letters, fixed, _) = box_place(now_steps.get(index).ok_or(EditFailed)?, column);
                put_mark_back(core, line_story(index), control, letters, fixed)?;
            }
            let numbered = !had_number || resolve(core, line_story(0)).is_ok_and(|(_, _, paragraph)| leading_note_number(paragraph));
            (numbered && story_marked_text(core, target).as_deref() == Ok(edited)).then_some(true).ok_or(EditFailed)
        })
    }

    /// What the edit box gives back for [`Self::story_overlap_text`]: the text typed around the
    /// marks goes in with the marks' 글자 겹치기 and 숨은 설명 kept where they now stand, and each
    /// mark taken out takes its control away (a 숨은 설명 with what it holds), as one edit. Marks
    /// cannot be typed or moved, and a note's text before its number cannot change. False when
    /// nothing changed.
    pub(crate) fn replace_story_overlap_text(
        &mut self, target: StoryParagraph, original: &str, edited: &str,
    ) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        if self.story_overlap_text(target)? != original {
            return Err(InvalidRange);
        }
        if original == edited {
            return Ok(false);
        }
        // One line a paragraph: Enter in the box splits a paragraph and taking a line break out
        // joins two, as Hangul 2024 does on the page (12-18).
        let lines = story_lines(&self.core, target)?;
        let (old, new): (Vec<&str>, Vec<&str>) = (original.split('\n').collect(), edited.split('\n').collect());
        if old.len() != lines.len() {
            return Err(UnsupportedContent);
        }
        if new.len() != lines.len() {
            return self.replace_story_line_count(target, &lines, original, edited);
        }
        let note = matches!(target, StoryParagraph::Note(_));
        let mut changes = Vec::new();
        for (index, line) in lines.iter().enumerate() {
            let (address, story, paragraph) = resolve(&self.core, *line)?;
            if let Some(change) = line_edit(*line, address, story, paragraph, note && index == 0, old[index], new[index])? {
                changes.push(change);
            }
        }
        let numbered: Vec<usize> = changes.iter().filter(|change| change.numbered).map(|change| change.address.paragraph).collect();
        self.atomic_edit(|core| {
            for change in changes {
                apply_line_edit(core, change)?;
            }
            for (index, line) in lines.iter().enumerate() {
                let (address, _, paragraph) = resolve(core, *line).map_err(failed)?;
                let number_kept = !numbered.contains(&address.paragraph) || leading_note_number(paragraph);
                if !number_kept || marked_text(paragraph, note && index == 0) != new[index] {
                    return Err(EditFailed);
                }
            }
            Ok(true)
        })
    }

    /// Each 글자 겹치기 of a cell paragraph of a table inside a table cell: the byte the caret
    /// stands at right after it and what the dialog shows for it.
    pub(crate) fn nested_cell_char_overlaps(&self, address: &NestedCellAddress) -> Vec<(usize, ModifyData)> {
        let Ok((paragraph, _)) = super::nested_cell::resolve_with(&self.core, address, true) else { return Vec::new() };
        overlaps(paragraph).into_iter().map(|(_, position, overlap)| (byte_at(&paragraph.text, position), overlap_data(overlap))).collect()
    }

    /// 글자 겹치기's 넣기 in a cell of a table inside a table cell, in place of `bytes`, as one
    /// edit (12-17: it goes in as a control there too). Gives the caret byte right after it.
    pub(crate) fn insert_nested_cell_char_overlap(
        &mut self, address: &NestedCellAddress, bytes: std::ops::Range<usize>, chars: &str, shape: u8, size: i8, inside: bool,
    ) -> Result<usize, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        if !super::char_overlap::valid_overlap(chars, shape) || bytes.start > bytes.end {
            return Err(InvalidRange);
        }
        let (paragraph, path) = super::nested_cell::resolve_with(&self.core, address, true)?;
        let start = paragraph.text.get(..bytes.start).ok_or(InvalidRange)?.chars().count();
        let count = paragraph.text.get(bytes.clone()).ok_or(InvalidRange)?.chars().count();
        if paragraph.control_text_positions().iter().any(|&slot| start < slot && slot < start + count) {
            return Err(UnsupportedContent);
        }
        let expected = {
            let mut text = paragraph.text.clone();
            text.replace_range(bytes.clone(), "");
            text
        };
        let control = new_overlap(paragraph, start, chars, shape, size, inside);
        let before = overlaps(paragraph).len();
        let BodyParagraph { section, paragraph: parent } = address.anchor;
        self.atomic_edit(|core| {
            if count > 0 {
                core.delete_text_in_cell_by_path(section, parent, &path, start, count).map(drop).map_err(failed)?;
            }
            core.insert_char_overlap_in_cell_by_path_native(section, parent, &path, start, control).map_err(failed)?;
            let (paragraph, _) = super::nested_cell::resolve_with(core, address, true).map_err(failed)?;
            let placed = overlaps(paragraph);
            (paragraph.text == expected && placed.len() == before + 1 && placed.iter().any(|&(_, position, _)| position == start))
                .then_some(()).ok_or(EditFailed)
        })?;
        Ok(bytes.start)
    }

    /// 고치기 (`Some`) or removal (`None`, Backspace right after it) of the 글자 겹치기 right before
    /// the caret byte `at` of a nested cell paragraph, as one edit; the text stays.
    pub(crate) fn change_nested_cell_char_overlap(
        &mut self, address: &NestedCellAddress, at: usize, change: Option<(&str, u8, i8, bool)>,
    ) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange};
        let (paragraph, path) = super::nested_cell::resolve_with(&self.core, address, true)?;
        let scalar = paragraph.text.get(..at).ok_or(InvalidRange)?.chars().count();
        let found = overlaps(paragraph);
        let (index, _, old) = *found.iter().rev().find(|&&(_, position, _)| position == scalar).ok_or(InvalidRange)?;
        let text = paragraph.text.clone();
        let replacement = match change {
            Some(change) => match changed_overlap(old, change)? {
                Some(control) => Some(control),
                None => return Ok(()),
            },
            None => None,
        };
        let expected = found.len() - usize::from(replacement.is_none());
        let BodyParagraph { section, paragraph: parent } = address.anchor;
        self.atomic_edit(|core| {
            match replacement {
                Some(control) => core.set_char_overlap_in_cell_by_path_native(section, parent, &path, index, control),
                None => core.delete_char_overlap_in_cell_by_path_native(section, parent, &path, index),
            }.map_err(failed)?;
            let (paragraph, _) = super::nested_cell::resolve_with(core, address, true).map_err(failed)?;
            (paragraph.text == text && overlaps(paragraph).len() == expected).then_some(()).ok_or(EditFailed)
        })
    }

    /// Typing with the caret in front of the 글자 겹치기 right before byte `at` of a nested cell
    /// paragraph (12-16, Hangul 2024 has a caret on each side of one; 12-17 the same in a table
    /// inside a table cell): `text` goes in front of it, as one edit. Gives the caret byte, still
    /// in front of it.
    pub(crate) fn type_before_nested_cell_char_overlap(
        &mut self, address: &NestedCellAddress, at: usize, text: &str,
    ) -> Result<usize, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        if text.is_empty() || text.chars().any(|ch| ch.is_control() && ch != '\t') {
            return Err(UnsupportedContent);
        }
        let (paragraph, _) = super::nested_cell::resolve_with(&self.core, address, true)?;
        let offset = paragraph.text.get(..at).ok_or(InvalidRange)?.chars().count();
        // The caret's side is in front of the last one there; any before it stay in front.
        // A 숨은 설명 there before it stays in front too.
        let here: Vec<&Control> = marks(paragraph).into_iter().filter(|&(_, position, _)| position == offset).map(|(_, _, control)| control).collect();
        if !matches!(here.last(), Some(Control::CharOverlap(_))) {
            return Err(InvalidRange);
        }
        let here = here.len();
        let mut expected = paragraph.text.clone();
        expected.insert_str(at, text);
        let typed = text.chars().count();
        let BodyParagraph { section, paragraph: parent } = address.anchor;
        self.atomic_edit(|core| {
            let (_, path) = super::nested_cell::resolve_with(core, address, true)?;
            core.insert_text_in_cell_by_path(section, parent, &path, offset, text).map_err(failed)?;
            settle_path_overlaps(core, address, offset, here - 1, typed)?;
            let (paragraph, _) = super::nested_cell::resolve_with(core, address, true).map_err(failed)?;
            let behind = overlaps(paragraph).iter().filter(|&&(_, position, _)| position == offset + typed).count();
            (paragraph.text == expected && behind >= 1).then_some(at + text.len()).ok_or(EditFailed)
        })
    }
}

/// `old` with the 고치기 values `change`, or `None` when they are its own.
fn changed_overlap(old: &CharOverlap, (chars, shape, size, inside): (&str, u8, i8, bool)) -> Result<Option<CharOverlap>, EditDocumentError> {
    if !super::char_overlap::valid_overlap(chars, shape) {
        return Err(EditDocumentError::InvalidRange);
    }
    let mut control = old.clone();
    control.chars = chars.chars().collect();
    control.border_type = shape;
    control.inner_char_size = size;
    control.expansion = u8::from(inside);
    Ok((overlap_data(&control) != overlap_data(old)).then_some(control))
}

#[cfg(test)]
mod tests {
    use ::rhwp::model::control::Control;

    use crate::{
        open_document, BodyNoteAddress, BodyNoteKind, BodyObjectAddress, BodyParagraph, CellParagraph, Document, DocumentFormat,
        HeaderFooterKind, ModifyData, PageRange, PageSimpleShape, StoryParagraph, TableAddress,
    };

    /// Hangul 2024 saved these (12-16): 본문⑫뒤 in the body, a 1×2 table whose first cell holds
    /// 칸⑫뒤 and second a 사각형 가 and a 테두리 없음 가나다, 각주 with the note 주⑫뒤, and a
    /// 머리말 머리⑫뒤; every ⑫ a 원 around 12, 글자 크기 조절 100 %.
    const HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-char-overlap-story.hwp");
    const HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-char-overlap-story.hwpx");
    const TEXT_BOX: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/textbox-vertical-alignment.hwpx");

    fn overlap(chars: &str, shape: u8, size: i8, inside: bool) -> ModifyData {
        ModifyData::CharOverlap { chars: chars.into(), shape, size, inside }
    }

    /// The body paragraph and control index of the first control `pick` accepts.
    fn find(document: &Document, pick: impl Fn(&Control) -> bool) -> (BodyParagraph, usize) {
        let section = &document.inner.core.document().sections[0];
        section.paragraphs.iter().enumerate().find_map(|(paragraph, owner)| {
            owner.controls.iter().position(&pick).map(|control| (BodyParagraph { section: 0, paragraph }, control))
        }).expect("control")
    }

    fn cell(document: &Document, column: u16) -> StoryParagraph {
        let (anchor, control) = find(document, |control| matches!(control, Control::Table(_)));
        StoryParagraph::Cell(CellParagraph { table: TableAddress { anchor, control }, row: 0, column, paragraph: 0 })
    }

    fn header(document: &Document) -> StoryParagraph {
        let owner = document.section_header_footers(0).unwrap().into_iter().find(|owner| owner.kind == HeaderFooterKind::Header).unwrap();
        StoryParagraph::HeaderFooter { owner, paragraph: 0 }
    }

    fn note(document: &Document) -> StoryParagraph {
        let (anchor, control) = find(document, |control| matches!(control, Control::Footnote(_)));
        StoryParagraph::Note(BodyNoteAddress { anchor, control, paragraph: 0, kind: BodyNoteKind::Footnote })
    }

    fn text(document: &Document, story: StoryParagraph) -> String {
        let core = &document.inner.core;
        super::resolve(core, story).unwrap().2.text.clone()
    }

    #[test]
    fn overlaps_in_cells_headers_and_notes_read_and_draw_as_hangul_saved_them() {
        for (label, bytes) in [("hwp", HWP), ("hwpx", HWPX)] {
            let document = open_document(bytes).unwrap();
            let circle = overlap("12", 1, -3, false);
            assert_eq!(document.story_char_overlaps(cell(&document, 0)), vec![("칸".len(), circle.clone())], "{label}");
            assert_eq!(document.story_char_overlaps(cell(&document, 1)), vec![(0, overlap("가", 3, -3, false)), (0, overlap("가나다", 0, -3, false))], "{label}");
            assert_eq!(document.story_char_overlaps(header(&document)), vec![("머리".len(), circle.clone())], "{label}");
            let note_text = text(&document, note(&document));
            assert_eq!(document.story_char_overlaps(note(&document)), vec![(note_text.find('뒤').unwrap(), circle.clone())], "{label}");
            // Each is drawn: a circle (or square) as marks and its letters as runs, in the header
            // above the body and in the note below it too.
            let layout = document.layout(PageRange(0..1)).unwrap();
            let page = &layout.pages[0];
            let marks = page.simple_shapes.iter().filter(|shape| matches!(shape, PageSimpleShape::Mark { .. })).count();
            assert!(marks >= 5, "{label}: {marks}");
            let y = |text: &str| page.text.iter().filter(|run| run.text == text).map(|run| run.baseline_y).collect::<Vec<_>>();
            let ones = y("1");
            let first = |letter: char| page.text.iter().find(|run| run.text.contains(letter)).map(|run| run.baseline_y).unwrap();
            let body = first('본');
            let footnote = first('각');
            assert!(ones.len() >= 4, "{label}: {ones:?}");
            assert!(ones.iter().any(|&at| at < body) && ones.iter().any(|&at| at > footnote + 50.0), "{label}: {ones:?} {body} {footnote}");
        }
    }

    #[test]
    fn overlaps_go_into_cells_headers_notes_and_text_boxes_and_come_out_again() {
        let text_box = {
            let document = open_document(TEXT_BOX).unwrap();
            let (anchor, control) = find(&document, |control| super::text_box_paragraphs(control).is_some_and(|story| !story.is_empty()));
            (document, StoryParagraph::TextBox { owner: BodyObjectAddress { anchor, control }, paragraph: 0 })
        };
        let fixtures = [HWP, HWPX].map(|bytes| open_document(bytes).unwrap());
        let mut cases: Vec<(Document, StoryParagraph)> = Vec::new();
        for document in fixtures {
            for story in [cell(&document, 0), header(&document), note(&document)] {
                cases.push((open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap(), story));
            }
        }
        cases.push(text_box);
        for (mut document, story) in cases {
            let before = text(&document, story);
            let old = document.story_char_overlaps(story);
            // At the first letter (a note starts with its number and a blank): the caret ends right
            // after it and the text keeps its letters.
            let lead = before.len() - before.trim_start().len();
            assert_eq!(document.insert_story_char_overlap(story, lead..lead, "가나", 7, 2, true), Ok(lead), "{story:?}");
            assert_eq!(text(&document, story), before, "{story:?}");
            let now = document.story_char_overlaps(story);
            assert_eq!(now.len(), old.len() + 1, "{story:?}");
            assert_eq!(now[0], (lead, overlap("가나", 7, 2, true)), "{story:?}");
            // 고치기 changes it in place; the same values change nothing.
            document.change_story_char_overlap(story, lead, Some(("3", 4, -5, false))).unwrap();
            document.change_story_char_overlap(story, lead, Some(("3", 4, -5, false))).unwrap();
            assert_eq!(document.story_char_overlaps(story)[0], (lead, overlap("3", 4, -5, false)), "{story:?}");
            // It stays through saving in both formats.
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(reopened.story_char_overlaps(story), document.story_char_overlaps(story), "{story:?} {format:?}");
                assert_eq!(text(&reopened, story), before, "{story:?} {format:?}");
            }
            // A selected letter becomes the 글자 겹치기.
            let first = before[lead..].chars().next().unwrap();
            let end = lead + first.len_utf8();
            if old.iter().all(|(at, _)| *at == lead || *at >= end) {
                assert_eq!(document.insert_story_char_overlap(story, lead..end, "A", 1, -3, false), Ok(lead), "{story:?}");
                assert_eq!(text(&document, story), format!("{}{}", &before[..lead], &before[end..]), "{story:?}");
                document.change_story_char_overlap(story, lead, None).unwrap();
            }
            // Backspace right after it takes it away; the text stays.
            document.change_story_char_overlap(story, lead, None).unwrap();
            assert_eq!(document.story_char_overlaps(story).len(), old.len(), "{story:?}");
            // What cannot be stored is refused and changes nothing.
            let kept = text(&document, story);
            for (chars, shape) in [("", 1), ("가 나", 1), ("1234567890", 1), ("가", 14)] {
                assert!(document.insert_story_char_overlap(story, lead..lead, chars, shape, -3, false).is_err(), "{chars:?} {shape}");
            }
            assert!(document.change_story_char_overlap(story, kept.len() + 1, None).is_err());
            assert_eq!(text(&document, story), kept, "{story:?}");
        }
    }

    #[test]
    fn the_cell_caret_stands_after_an_overlap_and_typing_goes_there() {
        let mut document = crate::new_document(crate::NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(crate::DocumentEdit::InsertTable { at: crate::TextPosition { paragraph: body, byte: 0 }, rows: 1, columns: 2 }).unwrap();
        let table = document.tables_in_paragraph(body).unwrap()[0];
        let paragraph = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        document.replace_cell_text(crate::CellTextRange { paragraph, bytes: 0..0 }, "앞뒤").unwrap();
        let story = StoryParagraph::Cell(paragraph);
        let at = "앞".len();
        assert_eq!(document.insert_story_char_overlap(story, at..at, "12", 1, -3, false), Ok(at));
        let caret = |document: &Document, byte: usize| document.cell_caret_rect(crate::CellTextPosition { paragraph, byte }).unwrap().x;
        // The caret right after it is one letter box right of the one before it.
        assert!(caret(&document, at) > caret(&document, 0) + 15.0, "{} {}", caret(&document, at), caret(&document, 0));
        assert!(caret(&document, "앞뒤".len()) > caret(&document, at) + 5.0);
        // Typing there goes after it, and at the end after one put there.
        document.replace_cell_text(crate::CellTextRange { paragraph, bytes: at..at }, "x").unwrap();
        assert_eq!(document.cell_paragraph_text(paragraph), Ok("앞x뒤"));
        assert_eq!(document.story_char_overlaps(story), vec![(at, overlap("12", 1, -3, false))]);
        let end = "앞x뒤".len();
        document.insert_story_char_overlap(story, end..end, "3", 3, -3, false).unwrap();
        document.replace_cell_text(crate::CellTextRange { paragraph, bytes: end..end }, "끝").unwrap();
        assert_eq!(document.cell_paragraph_text(paragraph), Ok("앞x뒤끝"));
        assert_eq!(document.story_char_overlaps(story).into_iter().map(|(byte, _)| byte).collect::<Vec<_>>(), vec![at, end]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.cell_paragraph_text(paragraph), Ok("앞x뒤끝"), "{format:?}");
            assert_eq!(reopened.story_char_overlaps(story), document.story_char_overlaps(story), "{format:?}");
        }
        // Typed on its front side, the text goes in front of it and the caret stays there; the
        // caret has a side drawn on each edge of it.
        let after = document.cell_caret_rect(crate::CellTextPosition { paragraph, byte: at }).unwrap();
        let (before, drawn) = document.char_overlap_caret_sides(after).unwrap();
        assert!(drawn == after && after.x - before.x > 10.0, "{before:?} {after:?}");
        assert_eq!(document.type_before_story_char_overlap(story, at, "Y"), Ok(at + 1));
        assert_eq!(document.cell_paragraph_text(paragraph), Ok("앞Yx뒤끝"));
        assert_eq!(document.story_char_overlaps(story).into_iter().map(|(byte, _)| byte).collect::<Vec<_>>(), vec![at + 1, end + 1]);
        assert!(document.type_before_story_char_overlap(story, 0, "Z").is_err());
    }

    #[test]
    fn text_typed_in_front_of_an_overlap_in_a_header_or_note_stays_in_front() {
        for bytes in [HWP, HWPX] {
            let mut document = open_document(bytes).unwrap();
            for story in [header(&document), note(&document)] {
                let (at, _) = document.story_char_overlaps(story)[0].clone();
                let before = text(&document, story);
                assert_eq!(document.type_before_story_char_overlap(story, at, "가"), Ok(at + "가".len()), "{story:?}");
                let mut wanted = before.clone();
                wanted.insert_str(at, "가");
                assert_eq!(text(&document, story), wanted, "{story:?}");
                assert_eq!(document.story_char_overlaps(story)[0].0, at + "가".len(), "{story:?}");
            }
        }
    }

    /// A 머리말 holding a 글자 겹치기 is edited in Jueony's box as its text with a mark where the
    /// overlap stands (Hangul edits it on the page with the caret on each side): typing on both
    /// sides keeps it between, 고치기 changes it, taking the mark out takes it away.
    #[test]
    fn a_header_with_an_overlap_is_edited_as_text_with_marks() {
        let mark = crate::OVERLAP_MARK;
        for bytes in [HWP, HWPX] {
            let mut document = open_document(bytes).unwrap();
            let story = header(&document);
            let StoryParagraph::HeaderFooter { owner, .. } = story else { unreachable!() };
            let circle = overlap("12", 1, -3, false);
            let original = document.story_overlap_text(story).unwrap();
            assert_eq!(original, format!("머리{mark}뒤"));
            assert_eq!(document.replace_story_overlap_text(story, &original, &original), Ok(false));
            // Text typed in front of it, right after it and at the end.
            let edited = format!("앞머리{mark}X뒤끝");
            assert_eq!(document.replace_story_overlap_text(story, &original, &edited), Ok(true));
            assert_eq!(document.story_overlap_text(story).unwrap(), edited);
            assert_eq!(text(&document, story), "앞머리X뒤끝");
            assert_eq!(document.story_char_overlaps(story), vec![("앞머리".len(), circle.clone())]);
            // Right in front of it the text stays in front.
            let typed = format!("앞머리Y{mark}X뒤끝");
            document.replace_story_overlap_text(story, &edited, &typed).unwrap();
            assert_eq!(document.story_char_overlaps(story), vec![("앞머리Y".len(), circle.clone())]);
            // A stale original or a typed mark is refused and changes nothing.
            assert!(document.replace_story_overlap_text(story, &edited, &typed).is_err());
            assert!(document.replace_story_overlap_text(story, &typed, &format!("{mark}{typed}")).is_err());
            assert_eq!(document.story_overlap_text(story).unwrap(), typed);
            // 고치기 and a second one, which both stay through saving in both formats.
            let at = "앞머리Y".len();
            document.change_story_char_overlap(story, at, Some(("가", 3, -3, false))).unwrap();
            let end = "앞머리YX뒤끝".len();
            document.insert_story_char_overlap(story, end..end, "3", 1, -3, false).unwrap();
            let both = format!("앞머리Y{mark}X뒤끝{mark}");
            assert_eq!(document.story_overlap_text(story).unwrap(), both);
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(reopened.story_overlap_text(story).unwrap(), both, "{format:?}");
                assert_eq!(reopened.story_char_overlaps(story), document.story_char_overlaps(story), "{format:?}");
            }
            // Taking a mark out (with a letter beside it) takes that one away; the other stays.
            let fewer = format!("앞머리YX뒤끝{mark}");
            assert_eq!(document.replace_story_overlap_text(story, &both, &fewer), Ok(true));
            assert_eq!(document.story_char_overlaps(story), vec![(end, overlap("3", 1, -3, false))]);
            assert_eq!(document.replace_story_overlap_text(story, &fewer, "앞머리YX뒤"), Ok(true));
            assert!(document.story_char_overlaps(story).is_empty());
            // With none left it is a plain 머리말 again.
            assert_eq!(document.header_footer_text(owner), Ok("앞머리YX뒤"));
            assert!(document.story_overlap_text(story).is_err());
        }
    }

    /// Hangul 2024 saved these (12-17, a private COM instance): a 2×2 table whose first row is
    /// merged and holds 합⑫끝 (원 안 12), and in the cell below 칸 and a 1×2 table whose first cell
    /// holds 안, a 사각형 가 and 뒤. Both overlaps are read where Hangul put them, and stay through
    /// Jueony's saving.
    #[test]
    fn overlaps_hangul_put_in_a_merged_cell_and_a_nested_table_read_back() {
        const MERGED_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-char-overlap-merged-nested.hwp");
        const MERGED_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-char-overlap-merged-nested.hwpx");
        for (label, bytes) in [("hwp", MERGED_HWP), ("hwpx", MERGED_HWPX)] {
            let document = open_document(bytes).unwrap();
            let (anchor, control) = find(&document, |control| matches!(control, Control::Table(_)));
            let merged = StoryParagraph::Cell(CellParagraph { table: TableAddress { anchor, control }, row: 0, column: 0, paragraph: 0 });
            let nested = crate::NestedCellAddress { anchor, path: vec![
                crate::CellPathStep { control, row: 1, column: 0, paragraph: 1 },
                crate::CellPathStep { control: 0, row: 0, column: 0, paragraph: 0 },
            ] };
            for reopened in [open_document(bytes).unwrap(), open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap(),
                open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap()] {
                assert_eq!(reopened.story_paragraph_text(merged), Ok("합끝"), "{label}");
                assert_eq!(reopened.story_char_overlaps(merged), vec![("합".len(), overlap("12", 1, -3, false))], "{label}");
                assert_eq!(reopened.nested_cell_text(&nested), Ok("안뒤"), "{label}");
                assert_eq!(reopened.nested_cell_char_overlaps(&nested), vec![("안".len(), overlap("가", 3, -3, false))], "{label}");
            }
        }
    }

    /// A merged cell is named by its first row and column; its paragraph takes, changes and loses
    /// a 글자 겹치기 as any cell does, and keeps it through saving.
    #[test]
    fn overlaps_go_into_a_merged_cell() {
        let mut document = crate::new_document(crate::NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        let table = document.insert_table_with_width(crate::TextPosition { paragraph: body, byte: 0 }, 2, 3, crate::PageLength(41954)).unwrap().table;
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        document.replace_cell_text(crate::CellTextRange { paragraph: cell, bytes: 0..0 }, "합친칸").unwrap();
        document.merge_table_cells(table, (0, 0), (0, 1)).unwrap();
        let story = StoryParagraph::Cell(cell);
        assert_eq!(document.story_paragraph_text(story), Ok("합친칸"));
        // The covered part of the merged cell is not a paragraph of its own.
        assert!(document.insert_story_char_overlap(StoryParagraph::Cell(CellParagraph { column: 1, ..cell }), 0..0, "1", 1, -3, false).is_err());
        let end = "합친칸".len();
        assert_eq!(document.insert_story_char_overlap(story, end..end, "12", 1, -3, false), Ok(end));
        document.change_story_char_overlap(story, end, Some(("가", 3, -3, false))).unwrap();
        assert_eq!(document.story_char_overlaps(story), vec![(end, overlap("가", 3, -3, false))]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.story_char_overlaps(story), document.story_char_overlaps(story), "{format:?}");
            assert_eq!(reopened.story_paragraph_text(story), Ok("합친칸"), "{format:?}");
        }
        let layout = document.layout(PageRange(0..1)).unwrap();
        assert!(layout.pages[0].text.iter().any(|run| run.text == "가"), "the overlap's letter is drawn");
        document.change_story_char_overlap(story, end, None).unwrap();
        assert!(document.story_char_overlaps(story).is_empty());
        assert_eq!(document.story_paragraph_text(story), Ok("합친칸"));
    }

    /// In a cell of a table inside a table cell: 넣기, typing on both sides, 고치기, saving and
    /// removal, as in a direct cell.
    #[test]
    fn overlaps_go_into_a_nested_table_cell() {
        let mut document = crate::new_document(crate::NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        let table = document.insert_table_with_width(crate::TextPosition { paragraph: body, byte: 0 }, 1, 2, crate::PageLength(41954)).unwrap().table;
        document.insert_table_in_cell(crate::CellTextPosition { paragraph: CellParagraph { table, row: 0, column: 0, paragraph: 0 }, byte: 0 }, 1, 2).unwrap();
        let address = document.nested_cell_sources().map(|(address, _)| address).next().unwrap();
        assert_eq!(address.path.len(), 2);
        document.type_nested_cell_text(&address, 0..0, "앞뒤").unwrap();
        let at = "앞".len();
        assert_eq!(document.insert_nested_cell_char_overlap(&address, at..at, "12", 1, -3, false), Ok(at));
        let circle = overlap("12", 1, -3, false);
        assert_eq!(document.nested_cell_char_overlaps(&address), vec![(at, circle.clone())]);
        assert_eq!(document.nested_cell_text(&address), Ok("앞뒤"));
        // Typing right after it goes after it; at the start and end the text goes around it.
        assert_eq!(document.type_nested_cell_text(&address, at..at, "x"), Ok(at + 1));
        assert_eq!(document.type_nested_cell_text(&address, 0..0, "s"), Ok(1));
        assert_eq!(document.nested_cell_text(&address), Ok("s앞x뒤"));
        let at = "s앞".len();
        assert_eq!(document.nested_cell_char_overlaps(&address), vec![(at, circle.clone())]);
        // A selection holding it is refused.
        assert!(document.type_nested_cell_text(&address, 1..at + 1, "z").is_err());
        document.change_nested_cell_char_overlap(&address, at, Some(("가나", 0, -3, false))).unwrap();
        let changed = vec![(at, overlap("가나", 0, -3, false))];
        assert_eq!(document.nested_cell_char_overlaps(&address), changed);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.nested_cell_char_overlaps(&address), changed, "{format:?}");
            assert_eq!(reopened.nested_cell_text(&address), Ok("s앞x뒤"), "{format:?}");
        }
        let layout = document.layout(PageRange(0..1)).unwrap();
        assert!(layout.pages[0].text.iter().any(|run| run.text.contains('가')), "the overlap's letters are drawn");
        // The view reads the paragraph and takes the caret there.
        let (outer, inner) = (address.path[0], address.path[1]);
        let owners = [crate::NestedTableOwner { row: outer.row, column: outer.column, paragraph: outer.paragraph, control: inner.control }];
        assert_eq!(document.cell_paragraph_text_at(table, &owners, inner.row, inner.column, inner.paragraph), Ok("s앞x뒤"));
        document.change_nested_cell_char_overlap(&address, at, None).unwrap();
        assert!(document.nested_cell_char_overlaps(&address).is_empty());
        assert_eq!(document.nested_cell_text(&address), Ok("s앞x뒤"));
        assert!(document.change_nested_cell_char_overlap(&address, at, None).is_err());
    }

    /// The caret in front of a 글자 겹치기 in a table inside a table cell (Hangul 2024 has a caret
    /// on each side of one there as in the body, 12-17): text typed there goes in front of it and
    /// the caret stays in front of it; after saving it is still behind the text.
    #[test]
    fn text_typed_in_front_of_a_nested_cell_overlap_stays_in_front_of_it() {
        let mut document = crate::new_document(crate::NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        let table = document.insert_table_with_width(crate::TextPosition { paragraph: body, byte: 0 }, 1, 2, crate::PageLength(41954)).unwrap().table;
        document.insert_table_in_cell(crate::CellTextPosition { paragraph: CellParagraph { table, row: 0, column: 0, paragraph: 0 }, byte: 0 }, 1, 2).unwrap();
        let address = document.nested_cell_sources().map(|(address, _)| address).next().unwrap();
        document.type_nested_cell_text(&address, 0..0, "앞뒤").unwrap();
        let at = "앞".len();
        document.insert_nested_cell_char_overlap(&address, at..at, "12", 1, -3, false).unwrap();
        let circle = overlap("12", 1, -3, false);
        assert_eq!(document.type_before_nested_cell_char_overlap(&address, at, "X"), Ok(at + 1));
        assert_eq!(document.nested_cell_text(&address), Ok("앞X뒤"));
        assert_eq!(document.nested_cell_char_overlaps(&address), vec![(at + 1, circle.clone())]);
        // Again from the caret it gave, which is still in front of it.
        assert_eq!(document.type_before_nested_cell_char_overlap(&address, at + 1, "가"), Ok(at + 1 + "가".len()));
        let behind = "앞X가".len();
        assert_eq!(document.nested_cell_char_overlaps(&address), vec![(behind, circle.clone())]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.nested_cell_text(&address), Ok("앞X가뒤"), "{format:?}");
            assert_eq!(reopened.nested_cell_char_overlaps(&address), vec![(behind, circle.clone())], "{format:?}");
        }
        // The view draws the caret at its position in front of it; the two sides are its box's edges.
        let (outer, inner) = (address.path[0], address.path[1]);
        let owners = vec![crate::NestedTableOwner { row: outer.row, column: outer.column, paragraph: outer.paragraph, control: inner.control }];
        let drawn = document.view_cell_caret(&crate::CellViewPosition {
            root: table, owners, row: inner.row, column: inner.column, paragraph: inner.paragraph, byte: behind,
        }).unwrap();
        let (before, after) = document.char_overlap_caret_sides(drawn).expect("the sides of the overlap");
        assert!((before.x - drawn.x).abs() < 1e-6 && after.x > before.x + 5.0, "{before:?} {after:?}");
        // Where no 글자 겹치기 stands, or with control text, it is refused and nothing changes.
        assert!(document.type_before_nested_cell_char_overlap(&address, 0, "z").is_err());
        assert!(document.type_before_nested_cell_char_overlap(&address, behind, "\n").is_err());
        assert!(document.type_before_nested_cell_char_overlap(&address, behind, "").is_err());
        assert_eq!(document.nested_cell_text(&address), Ok("앞X가뒤"));
    }
}
