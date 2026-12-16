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
use crate::{BodyNoteKind, EditDocumentError, HeaderFooterKind, ModifyData, StoryParagraph};

/// Where the engine finds a story paragraph: section, body paragraph, control, cell (0 for
/// anything but a table) and paragraph.
#[derive(Clone, Copy)]
struct Address {
    section: usize,
    parent: usize,
    control: usize,
    cell: usize,
    paragraph: usize,
}

/// How the selected text of a story paragraph is taken out before the control goes in.
enum Story {
    Cell,
    HeaderFooter(bool, u8),
    Note,
}

fn text_box_paragraphs(control: &Control) -> Option<&Vec<Paragraph>> {
    match control {
        Control::Shape(shape) if !matches!(shape.as_ref(), ShapeObject::Chart(_) | ShapeObject::Ole(_)) => {
            Some(&shape.drawing()?.text_box.as_ref()?.paragraphs)
        }
        _ => None,
    }
}

/// The paragraph `target` names, where it is, and how its text is edited.
fn resolve(core: &DocumentCore, target: StoryParagraph) -> Result<(Address, Story, &Paragraph), EditDocumentError> {
    use EditDocumentError::{ParagraphNotFound, UnsupportedContent};
    let host = |anchor| body_paragraph(core, anchor).ok_or(ParagraphNotFound);
    match target {
        StoryParagraph::Cell(cell) => {
            let table = super::body_table(core, cell.table).ok_or(ParagraphNotFound)?;
            if table.common.locked {
                return Err(UnsupportedContent);
            }
            let (index, owner) = super::unmerged_cell(table, cell.row, cell.column)?;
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
}
