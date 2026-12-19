//! 숨은 설명 outside the body text: in table cells (a merged one by its first row and column, and
//! the cells of a table inside a table cell), text boxes, 머리말/꼬리말 and 각주/미주.
//!
//! Hangul 2024 (12-17, a private COM instance running `Comment` with the caret in each place):
//! a 1×2 table's cell, a merged cell, a cell of a table inside a table cell, a 머리말, a 꼬리말, a
//! 각주 and a 미주 all take a new 숨은 설명 there. The caret goes into it (list 3 in the cell,
//! paragraph 0, letter 0), and `CloseEx` puts it back right after the comment in that paragraph
//! (letter 1 + 8). The saved HWPX holds `hp:hiddenComment` in that paragraph's run (inside
//! `hp:tbl`, `hp:header`, `hp:footNote`, `hp:endNote`), its one paragraph in style 0 (바탕글)
//! whatever the header's style is. The engine puts it in and takes it out as it does a 글자
//! 겹치기 there (patch `-zzo`); its paragraphs change as the body comment's do.

use ::rhwp::model::control::Control;
use ::rhwp::model::document::Document as Model;
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::DocumentCore;

use super::char_overlap_story::{origin_cell, resolve as resolve_story, Address};
use super::hidden_comment::{comment_scalars, info_grew, new_comment};
use super::modify_data::{keep_stored, stored_before};
use super::{body_paragraph, EngineDocument};
use crate::{CellPathStep, CommentParagraph, EditDocumentError, NestedCellAddress, TextPosition};

/// One step from a paragraph into a paragraph its control holds: (control, cell index or 0,
/// paragraph), as the engine's cell paths name them.
type Step = (usize, usize, usize);

/// Where a story or nested cell paragraph is: its section, the body paragraph holding it and the
/// steps in.
pub(super) struct Located {
    pub(super) section: usize,
    pub(super) parent: usize,
    pub(super) steps: Vec<Step>,
}

/// The cell paragraph a nested cell address names, merged cells by their first row and column.
fn resolve_nested<'a>(core: &'a DocumentCore, address: &NestedCellAddress) -> Result<(Located, &'a Paragraph), EditDocumentError> {
    use EditDocumentError::{InvalidRange, ParagraphNotFound, UnsupportedContent};
    if address.path.len() < 2 {
        return Err(InvalidRange);
    }
    let mut host = body_paragraph(core, address.anchor).ok_or(ParagraphNotFound)?;
    let mut steps = Vec::with_capacity(address.path.len());
    for &CellPathStep { control, row, column, paragraph } in &address.path {
        let Some(Control::Table(table)) = host.controls.get(control) else { return Err(ParagraphNotFound) };
        let (index, cell) = origin_cell(table, row, column)?;
        if table.common.locked || !super::sources::supports_cell_source(cell) {
            return Err(UnsupportedContent);
        }
        host = cell.paragraphs.get(paragraph).ok_or(ParagraphNotFound)?;
        steps.push((control, index, paragraph));
    }
    Ok((Located { section: address.anchor.section, parent: address.anchor.paragraph, steps }, host))
}

/// The paragraph `place` names and where it is (a body paragraph has no steps).
pub(super) fn locate<'a>(core: &'a DocumentCore, place: &CommentParagraph) -> Result<(Located, &'a Paragraph), EditDocumentError> {
    match place {
        CommentParagraph::Body(target) => {
            let paragraph = body_paragraph(core, *target).ok_or(EditDocumentError::ParagraphNotFound)?;
            Ok((Located { section: target.section, parent: target.paragraph, steps: Vec::new() }, paragraph))
        }
        CommentParagraph::Story(story) => {
            let (Address { section, parent, control, cell, paragraph: row }, _, paragraph) = resolve_story(core, *story)?;
            Ok((Located { section, parent, steps: vec![(control, cell, row)] }, paragraph))
        }
        CommentParagraph::NestedCell(address) => resolve_nested(core, address),
        CommentParagraph::InnerBox { holder, control, paragraph } => {
            let (mut located, host) = locate(core, holder)?;
            let inner = host.controls.get(*control).and_then(super::char_overlap_story::text_box_paragraphs)
                .and_then(|paragraphs| paragraphs.get(*paragraph)).ok_or(EditDocumentError::ParagraphNotFound)?;
            located.steps.push((*control, 0, *paragraph));
            Ok((located, inner))
        }
        CommentParagraph::Whole(_) | CommentParagraph::Note(_) => Err(EditDocumentError::InvalidRange),
    }
}

/// The paragraph at `located` in `model`, to change.
pub(super) fn paragraph_mut<'a>(model: &'a mut Model, located: &Located) -> Option<&'a mut Paragraph> {
    let mut paragraph = model.sections.get_mut(located.section)?.paragraphs.get_mut(located.parent)?;
    for &(control, cell, row) in &located.steps {
        let next = match paragraph.controls.get_mut(control)? {
            Control::Table(table) => table.cells.get_mut(cell)?.paragraphs.get_mut(row)?,
            Control::Header(story) if cell == 0 => story.paragraphs.get_mut(row)?,
            Control::Footer(story) if cell == 0 => story.paragraphs.get_mut(row)?,
            Control::Footnote(note) if cell == 0 => note.paragraphs.get_mut(row)?,
            Control::Endnote(note) if cell == 0 => note.paragraphs.get_mut(row)?,
            Control::Shape(shape) if cell == 0 => shape.drawing_mut()?.text_box.as_mut()?.paragraphs.get_mut(row)?,
            _ => return None,
        };
        paragraph = next;
    }
    Some(paragraph)
}

/// The paragraphs of the 숨은 설명 that is control `control` of `paragraph`.
fn comment_in(paragraph: &Paragraph, control: usize) -> Result<&[Paragraph], EditDocumentError> {
    match paragraph.controls.get(control) {
        Some(Control::HiddenComment(comment)) => Ok(&comment.paragraphs),
        _ => Err(EditDocumentError::InvalidRange),
    }
}

fn failed<T>(_: T) -> EditDocumentError {
    EditDocumentError::EditFailed
}

/// After an edit inside a body paragraph's control, gives Hangul's own HWP section its stored
/// records back with only that paragraph written again, when the engine writes it as stored;
/// otherwise the section is written from the model, as other edits in cells and notes are.
pub(super) fn keep_records(core: &mut DocumentCore, section: usize, before: Option<&::rhwp::model::document::Section>) {
    if let Some(before) = before {
        keep_stored(core, section, before, None);
    }
}

/// How many 숨은 설명 of `paragraph` sit at text scalar `scalar`.
pub(super) fn comments_at(paragraph: &Paragraph, scalar: usize) -> usize {
    comment_scalars(paragraph).into_iter().filter(|&(_, position)| position == scalar).count()
}

/// After text was typed at text scalar `start` of a cell (or text box) paragraph where `held` 숨은
/// 설명 sat, puts back in front of the typed text those the core carried behind it: text typed
/// where a comment sits goes after it, as in the body (Hangul's caret after 닫기 stands right
/// after it).
pub(super) fn hold_cell_comments(
    core: &mut DocumentCore, (section, parent, control, cell, row): (usize, usize, usize, usize, usize), start: usize, held: usize,
    target: crate::StoryParagraph,
) -> Result<(), EditDocumentError> {
    let read = |core: &DocumentCore| resolve_story(core, target).map(|(_, _, paragraph)| paragraph.clone());
    for _ in 0..held {
        let paragraph = read(core).map_err(failed)?;
        if comments_at(&paragraph, start) >= held {
            return Ok(());
        }
        let &(index, _) = comment_scalars(&paragraph).iter().find(|&&(_, position)| position > start).ok_or(EditDocumentError::EditFailed)?;
        let Some(Control::HiddenComment(moved)) = paragraph.controls.get(index).cloned() else { return Err(EditDocumentError::EditFailed) };
        core.delete_hidden_comment_in_story_native(section, parent, control, cell, row, index).map_err(failed)?;
        core.insert_hidden_comment_in_story_native(section, parent, control, cell, row, start, *moved).map_err(failed)?;
    }
    let paragraph = read(core).map_err(failed)?;
    (comments_at(&paragraph, start) >= held).then_some(()).ok_or(EditDocumentError::EditFailed)
}

/// A story paragraph whose only controls are 숨은 설명 and that holds nothing else the caret could
/// not pass: a text box's is typed in beside them.
pub(super) fn comments_only(paragraph: &Paragraph) -> bool {
    !paragraph.controls.is_empty()
        && paragraph.controls.iter().all(|control| matches!(control, Control::HiddenComment(_) | Control::Equation(_)))
        && !super::has_unmapped_annotations(paragraph)
        && !paragraph.text.chars().any(char::is_control)
}

/// Typing in a text box paragraph holding 숨은 설명 ([`comments_only`]): `bytes` become
/// `replacement`, text typed where a comment sits going after it (Hangul 2024, 12-18: after 닫기
/// the caret stands right after the comment in the box and `끝` typed there follows it). An edit
/// over a comment's place is refused, as in a cell. False when nothing changed.
pub(super) fn type_beside_comments(
    core: &mut DocumentCore, target: crate::StoryParagraph, bytes: std::ops::Range<usize>, replacement: &str,
) -> Result<bool, EditDocumentError> {
    use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
    if replacement.chars().any(char::is_control) {
        return Err(UnsupportedContent);
    }
    let (address, _, paragraph) = resolve_story(core, target)?;
    if !comments_only(paragraph) {
        return Err(UnsupportedContent);
    }
    let selected = paragraph.text.get(bytes.clone()).ok_or(InvalidRange)?;
    if selected == replacement {
        return Ok(false);
    }
    let start = paragraph.text[..bytes.start].chars().count();
    let count = selected.chars().count();
    if paragraph.control_text_positions().iter().any(|&slot| start < slot && slot < start + count) {
        return Err(UnsupportedContent);
    }
    let held = if replacement.is_empty() { 0 } else { comments_at(paragraph, start) };
    let mut expected = paragraph.text.clone();
    expected.replace_range(bytes, replacement);
    let Address { section, parent, control, cell, paragraph: row } = address;
    if count > 0 {
        core.delete_text_in_cell_native(section, parent, control, cell, row, start, count).map_err(failed)?;
    }
    if !replacement.is_empty() {
        core.insert_text_in_cell_native(section, parent, control, cell, row, start, replacement).map_err(failed)?;
    }
    if held > 0 {
        hold_cell_comments(core, (section, parent, control, cell, row), start, held, target)?;
    }
    let (_, _, after) = resolve_story(core, target).map_err(failed)?;
    (after.text == expected).then_some(true).ok_or(EditFailed)
}

impl EngineDocument {
    /// Each 숨은 설명 of the paragraph `place`: the byte the caret stands at right after it and
    /// its control index.
    pub(crate) fn hidden_comments_in(&self, place: &CommentParagraph) -> Vec<(usize, usize)> {
        if let CommentParagraph::Whole(story) = place {
            return if self.edited_story_exists(*story) { vec![(0, 0)] } else { Vec::new() };
        }
        if let CommentParagraph::Note(holder) = place {
            return self.notes_held(holder);
        }
        let Ok((_, paragraph)) = locate(&self.core, place) else { return Vec::new() };
        comment_scalars(paragraph).into_iter()
            .map(|(index, scalar)| (paragraph.text.char_indices().nth(scalar).map_or(paragraph.text.len(), |(byte, _)| byte), index))
            .collect()
    }

    /// 입력 > 주석 > 숨은 설명 at byte `byte` of the paragraph `place`: a new, empty 숨은 설명 as
    /// Hangul 2024 makes one, as one edit. Gives its control index.
    pub(crate) fn insert_hidden_comment_in(&mut self, place: &CommentParagraph, byte: usize) -> Result<usize, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange};
        if let CommentParagraph::Body(paragraph) = place {
            return self.insert_hidden_comment(TextPosition { paragraph: *paragraph, byte });
        }
        let (located, paragraph) = locate(&self.core, place)?;
        let offset = paragraph.text.get(..byte).ok_or(InvalidRange)?.chars().count();
        let (text, count) = (paragraph.text.clone(), paragraph.controls.len());
        let comment = new_comment(self.core.document());
        let kept = stored_before(&self.core, located.section)?;
        let place = place.clone();
        self.atomic_edit(|core| {
            let Located { section, parent, ref steps } = located;
            let control = match steps.as_slice() {
                &[(control, cell, row)] => core.insert_hidden_comment_in_story_native(section, parent, control, cell, row, offset, comment),
                path => core.insert_hidden_comment_in_cell_by_path_native(section, parent, path, offset, comment),
            }.map_err(failed)?;
            keep_records(core, section, kept.as_ref());
            let (_, paragraph) = locate(core, &place).map_err(failed)?;
            let placed = paragraph.text == text && paragraph.controls.len() == count + 1
                && matches!(paragraph.controls.get(control), Some(Control::HiddenComment(_)));
            placed.then_some(control).ok_or(EditFailed)
        })
    }

    /// The 숨은 설명 that is control `control` of `place` taken away with what it holds, as one
    /// edit; the text stays.
    pub(crate) fn delete_hidden_comment_in(&mut self, place: &CommentParagraph, control: usize) -> Result<(), EditDocumentError> {
        use EditDocumentError::EditFailed;
        if let CommentParagraph::Body(paragraph) = place {
            comment_in(body_paragraph(&self.core, *paragraph).ok_or(EditDocumentError::ParagraphNotFound)?, control)?;
            return self.delete_marked_control(*paragraph, control);
        }
        if let CommentParagraph::Whole(story) = place {
            return self.delete_edited_story(*story);
        }
        if let CommentParagraph::Note(holder) = place {
            return self.edit_annotation(&crate::AnnotationEdit::DeleteNote(crate::ControlPlace { paragraph: (**holder).clone(), control }));
        }
        let (located, paragraph) = locate(&self.core, place)?;
        comment_in(paragraph, control)?;
        let (text, count) = (paragraph.text.clone(), paragraph.controls.len());
        let kept = stored_before(&self.core, located.section)?;
        let place = place.clone();
        self.atomic_edit(|core| {
            let Located { section, parent, ref steps } = located;
            match steps.as_slice() {
                &[(owner, cell, row)] => core.delete_hidden_comment_in_story_native(section, parent, owner, cell, row, control),
                path => core.delete_hidden_comment_in_cell_by_path_native(section, parent, path, control),
            }.map_err(failed)?;
            keep_records(core, section, kept.as_ref());
            let (_, paragraph) = locate(core, &place).map_err(failed)?;
            (paragraph.text == text && paragraph.controls.len() + 1 == count).then_some(()).ok_or(EditFailed)
        })
    }

    /// 숨은 설명's editing screen for the comment that is control `control` of `place`.
    pub(crate) fn hidden_comment_story_in(&self, place: &CommentParagraph, control: usize) -> Result<Vec<u8>, EditDocumentError> {
        if let CommentParagraph::Whole(story) = place {
            return self.story_screen(*story, 0).map(|screen| screen.document);
        }
        if let CommentParagraph::Note(holder) = place {
            return self.note_screen(&crate::ControlPlace { paragraph: (**holder).clone(), control }, 0, None).map(|screen| screen.document);
        }
        let (located, paragraph) = locate(&self.core, place)?;
        let paragraphs = comment_in(paragraph, control)?.to_vec();
        self.comment_screen(paragraphs, located.section)
    }

    /// Closing the editing screen of the comment that is control `control` of `place`: it takes
    /// the paragraphs of `story`, with their 글자·문단 모양, tables and pictures, as one edit.
    pub(crate) fn set_hidden_comment_story_in(&mut self, place: &CommentParagraph, control: usize, story: &[u8]) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange};
        if let CommentParagraph::Body(paragraph) = place {
            return self.set_hidden_comment_story(*paragraph, control, story);
        }
        if let CommentParagraph::Whole(target) = place {
            return self.set_edited_story(*target, story);
        }
        if let CommentParagraph::Note(holder) = place {
            return self.set_note_story(holder, control, story);
        }
        let (located, paragraph) = locate(&self.core, place)?;
        comment_in(paragraph, control)?;
        let (paragraphs, merged) = self.story_paragraphs(located.section, story)?;
        let kept = stored_before(&self.core, located.section)?;
        let mut staged = self.core.document().clone();
        if info_grew(&staged.doc_info, &merged.doc_info) || staged.bin_data_content.len() != merged.bin_data_content.len() {
            staged.doc_info = merged.doc_info;
            staged.bin_data_content = merged.bin_data_content;
        }
        let Some(Control::HiddenComment(comment)) = paragraph_mut(&mut staged, &located).and_then(|paragraph| paragraph.controls.get_mut(control)) else {
            return Err(InvalidRange);
        };
        comment.paragraphs = paragraphs;
        staged.sections.get_mut(located.section).ok_or(InvalidRange)?.raw_stream = None;
        let place = place.clone();
        self.atomic_edit(|core| {
            core.set_document(staged);
            keep_records(core, located.section, kept.as_ref());
            let (_, paragraph) = locate(core, &place).map_err(failed)?;
            comment_in(paragraph, control).map(drop).map_err(|_| EditFailed)
        })
    }
}

#[cfg(test)]
mod tests {
    use ::rhwp::model::control::Control;

    use crate::{
        open_document, BodyNoteAddress, BodyNoteKind, BodyParagraph, CellParagraph, CellPathStep, CommentParagraph, Document,
        DocumentFormat, HeaderFooterKind, NestedCellAddress, StoryParagraph, TableAddress,
    };

    /// Hangul 2024 saved these (12-17, a private COM instance): `앞` and a 1×2 table whose first
    /// cell holds `칸`, a 숨은 설명 `설명` and `뒤`.
    const CELL_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-hidden-comment-cell.hwp");
    const CELL_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-hidden-comment-cell.hwpx");
    /// A 1×1 table holding `밖` and a 1×1 table whose cell holds `안` and a 숨은 설명 `설명`.
    const NESTED_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-hidden-comment-nested.hwpx");
    /// A 머리말 `머리` holding a 숨은 설명 `설명`.
    const HEADER_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-hidden-comment-header.hwpx");
    /// `본문` with a 각주 ` 주` and a 미주 ` 미`, each holding a 숨은 설명 `설명`.
    const NOTES_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-hidden-comment-notes.hwp");
    const NOTES_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-hidden-comment-notes.hwpx");
    const TEXT_BOX: &[u8] = include_bytes!("../../../../apps/editor-native/tests/fixtures/textbox-vertical-alignment.hwpx");

    fn find(document: &Document, pick: impl Fn(&Control) -> bool) -> (BodyParagraph, usize) {
        let core = &document.inner.core;
        core.document().sections.iter().enumerate().find_map(|(section, body)| body.paragraphs.iter().enumerate().find_map(|(paragraph, item)| {
            item.controls.iter().position(&pick).map(|control| (BodyParagraph { section, paragraph }, control))
        })).expect("the control is there")
    }

    fn first_cell(document: &Document) -> CommentParagraph {
        let (anchor, control) = find(document, |control| matches!(control, Control::Table(_)));
        CommentParagraph::Story(StoryParagraph::Cell(CellParagraph { table: TableAddress { anchor, control }, row: 0, column: 0, paragraph: 0 }))
    }

    fn nested_cell(document: &Document) -> CommentParagraph {
        let (anchor, control) = find(document, |control| matches!(control, Control::Table(_)));
        let core = &document.inner.core;
        let Some(Control::Table(outer)) = core.document().sections[anchor.section].paragraphs[anchor.paragraph].controls.get(control) else { unreachable!() };
        let (row, inner) = outer.cells[0].paragraphs.iter().enumerate()
            .find_map(|(row, paragraph)| paragraph.controls.iter().position(|item| matches!(item, Control::Table(_))).map(|inner| (row, inner)))
            .expect("a table inside the cell");
        CommentParagraph::NestedCell(NestedCellAddress { anchor, path: vec![
            CellPathStep { control, row: 0, column: 0, paragraph: row },
            CellPathStep { control: inner, row: 0, column: 0, paragraph: 0 },
        ] })
    }

    fn header(document: &Document) -> CommentParagraph {
        let owner = document.section_header_footers(0).unwrap().into_iter().find(|owner| owner.kind == HeaderFooterKind::Header).unwrap();
        CommentParagraph::Story(StoryParagraph::HeaderFooter { owner, paragraph: 0 })
    }

    fn note(document: &Document, kind: BodyNoteKind) -> CommentParagraph {
        let (anchor, control) = find(document, |control| match kind {
            BodyNoteKind::Footnote => matches!(control, Control::Footnote(_)),
            BodyNoteKind::Endnote => matches!(control, Control::Endnote(_)),
        });
        CommentParagraph::Story(StoryParagraph::Note(BodyNoteAddress { anchor, control, kind, paragraph: 0 }))
    }

    /// The text of the comment's paragraphs, a line each.
    fn comment_text(document: &Document, place: &CommentParagraph, control: usize) -> String {
        let story = document.hidden_comment_story_in(place, control).unwrap();
        let screen = open_document(&story).unwrap();
        let core = &screen.inner.core;
        core.document().sections[0].paragraphs.iter().map(|paragraph| paragraph.text.clone()).collect::<Vec<_>>().join("\n")
    }

    fn reopen(document: &Document, format: DocumentFormat) -> Document {
        open_document(&document.encode(format).unwrap()).unwrap()
    }

    #[test]
    fn comments_hangul_put_in_cells_headers_and_notes_read_back() {
        for (label, bytes) in [("hwp", CELL_HWP), ("hwpx", CELL_HWPX)] {
            let document = open_document(bytes).unwrap();
            let cell = first_cell(&document);
            let found = document.hidden_comments_in(&cell);
            assert_eq!(found, vec![("칸".len(), 0)], "{label}");
            assert_eq!(comment_text(&document, &cell, 0), "설명", "{label}");
        }
        let document = open_document(NESTED_HWPX).unwrap();
        let nested = nested_cell(&document);
        let [(at, control)] = document.hidden_comments_in(&nested)[..] else { panic!("one comment in the nested cell") };
        assert_eq!(at, "안".len());
        assert_eq!(comment_text(&document, &nested, control), "설명");
        let document = open_document(HEADER_HWPX).unwrap();
        let place = header(&document);
        let [(_, control)] = document.hidden_comments_in(&place)[..] else { panic!("one comment in the header") };
        assert_eq!(comment_text(&document, &place, control), "설명");
        for (label, bytes) in [("hwp", NOTES_HWP), ("hwpx", NOTES_HWPX)] {
            let document = open_document(bytes).unwrap();
            for kind in [BodyNoteKind::Footnote, BodyNoteKind::Endnote] {
                let place = note(&document, kind);
                let [(_, control)] = document.hidden_comments_in(&place)[..] else { panic!("one comment in the {kind:?} ({label})") };
                assert_eq!(comment_text(&document, &place, control), "설명", "{label} {kind:?}");
            }
        }
    }

    /// A new comment goes into a cell, a nested cell, a header and a note as Hangul makes one
    /// (one empty paragraph in style 0), is edited through its screen and taken away again, each
    /// as one edit, and comes back from HWP and HWPX.
    #[test]
    fn comments_go_into_cells_headers_notes_and_text_boxes_and_come_out_again() {
        let text_box = {
            let document = open_document(TEXT_BOX).unwrap();
            let (anchor, control) = find(&document, |control| matches!(control, Control::Shape(shape) if shape.drawing().is_some_and(|drawing| drawing.text_box.is_some())));
            CommentParagraph::Story(StoryParagraph::TextBox { owner: crate::BodyObjectAddress { anchor, control }, paragraph: 0 })
        };
        let cases: Vec<(&str, &[u8], fn(&Document) -> CommentParagraph)> = vec![
            ("cell hwp", CELL_HWP, first_cell),
            ("cell hwpx", CELL_HWPX, first_cell),
            ("nested", NESTED_HWPX, nested_cell),
            ("header", HEADER_HWPX, header),
            ("footnote hwp", NOTES_HWP, |document| note(document, BodyNoteKind::Footnote)),
            ("endnote hwpx", NOTES_HWPX, |document| note(document, BodyNoteKind::Endnote)),
        ];
        let mut places: Vec<(String, Document, CommentParagraph)> = cases.into_iter().map(|(label, bytes, place)| {
            let document = open_document(bytes).unwrap();
            let place = place(&document);
            (label.to_owned(), document, place)
        }).collect();
        places.push(("text box".to_owned(), open_document(TEXT_BOX).unwrap(), text_box));
        for (label, mut document, place) in places {
            let before = document.hidden_comments_in(&place);
            let text = paragraph_text(&document, &place);
            // At the paragraph's end, where the caret stands after typing.
            let end = text.len();
            let control = document.insert_hidden_comment_in(&place, end).unwrap();
            let after = document.hidden_comments_in(&place);
            assert_eq!(after.len(), before.len() + 1, "{label}");
            assert_eq!(after.last(), Some(&(end, control)), "{label} {text:?}: {after:?}");
            assert_eq!(paragraph_text(&document, &place), text, "{label}: the text stays");
            assert_eq!(comment_text(&document, &place, control), "", "{label}: one empty paragraph");
            // Its screen, edited.
            let story = document.hidden_comment_story_in(&place, control).unwrap();
            let mut screen = open_document(&story).unwrap();
            let core = &screen.inner.core;
            let last = core.document().sections[0].paragraphs.len() - 1;
            screen.inner.core.insert_text_native(0, last, 0, "새 설명").unwrap();
            let edited = screen.encode(if story.starts_with(b"PK") { DocumentFormat::Hwpx } else { DocumentFormat::Hwp }).unwrap();
            document.set_hidden_comment_story_in(&place, control, &edited).unwrap();
            assert_eq!(comment_text(&document, &place, control), "새 설명", "{label}");
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = reopen(&document, format);
                let again = place_again(&reopened, &place);
                let found = reopened.hidden_comments_in(&again);
                assert_eq!(found.len(), before.len() + 1, "{label} {format:?}");
                let (_, first) = *found.last().unwrap();
                assert_eq!(comment_text(&reopened, &again, first), "새 설명", "{label} {format:?}");
                assert_eq!(paragraph_text(&reopened, &again), text, "{label} {format:?}");
            }
            // Taken away, the text staying; the old ones stay.
            document.delete_hidden_comment_in(&place, control).unwrap();
            assert_eq!(document.hidden_comments_in(&place), before, "{label}");
            assert_eq!(paragraph_text(&document, &place), text, "{label}");
            assert!(document.delete_hidden_comment_in(&place, 99).is_err(), "{label}");
        }
    }

    fn paragraph_text(document: &Document, place: &CommentParagraph) -> String {
        super::locate(&document.inner.core, place).unwrap().1.text.clone()
    }

    /// `place` read in a reopened document: the same address (the files keep the control order).
    fn place_again(_document: &Document, place: &CommentParagraph) -> CommentParagraph {
        place.clone()
    }

    /// A cell holding a comment still takes typing; text typed where the comment sits goes after
    /// it, as in the body, and the comment stays through saving.
    #[test]
    fn a_cell_holding_a_comment_takes_typing_after_the_comment() {
        for (label, bytes) in [("hwp", CELL_HWP), ("hwpx", CELL_HWPX)] {
            let mut document = open_document(bytes).unwrap();
            let place = first_cell(&document);
            let CommentParagraph::Story(story @ StoryParagraph::Cell(cell)) = place.clone() else { unreachable!() };
            let at = "칸".len();
            document.replace_cell_text(crate::CellTextRange { paragraph: cell, bytes: at..at }, "X").unwrap();
            assert_eq!(document.story_paragraph_text(story), Ok("칸X뒤"), "{label}");
            assert_eq!(document.hidden_comments_in(&place), vec![(at, 0)], "{label}: the comment stays in front of X");
            document.replace_cell_text(crate::CellTextRange { paragraph: cell, bytes: 0..0 }, "A").unwrap();
            assert_eq!(document.story_paragraph_text(story), Ok("A칸X뒤"), "{label}");
            assert_eq!(document.hidden_comments_in(&place), vec![("A칸".len(), 0)], "{label}");
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = reopen(&document, format);
                assert_eq!(reopened.story_paragraph_text(story), Ok("A칸X뒤"), "{label} {format:?}");
                assert_eq!(comment_text(&reopened, &place, 0), "설명", "{label} {format:?}");
            }
        }
    }

    /// Jueony's 머리말/꼬리말 and 각주/미주 edit boxes show a 숨은 설명 as [`crate::HIDDEN_COMMENT_MARK`]
    /// (12-17: Hangul 2024 edits such a header or note on the page with the caret on each side of
    /// the comment): text typed around the mark goes around the comment, which keeps what it
    /// holds; a 글자 겹치기 beside it keeps its own mark and order; taking the mark out takes the
    /// comment away; and a note's text before its number stays.
    #[test]
    fn header_and_note_boxes_edit_around_a_comment_mark() {
        use crate::{HIDDEN_COMMENT_MARK as COMMENT, OVERLAP_MARK as OVERLAP};
        // Hangul's 머리말 `머리` with a 숨은 설명 `설명`, and one put in by Jueony.
        let mut new_header = crate::new_document(crate::NewDocument::default()).unwrap();
        let owner = new_header.create_header_footer(0, HeaderFooterKind::Header, crate::HeaderFooterPages::All).unwrap();
        let story = StoryParagraph::HeaderFooter { owner, paragraph: 0 };
        new_header.replace_header_footer_text(owner, 0..0, "머리").unwrap();
        new_header.insert_hidden_comment_in(&CommentParagraph::Story(story), "머리".len()).unwrap();
        for (label, mut document) in [("hangul", open_document(HEADER_HWPX).unwrap()), ("new", new_header)] {
            let place = header(&document);
            let CommentParagraph::Story(story) = place.clone() else { unreachable!() };
            let plain = document.story_paragraph_text(story).unwrap().to_owned();
            let marked = document.story_overlap_text(story).unwrap();
            assert_eq!(marked.matches(COMMENT).count(), 1, "{label}: {marked:?}");
            let [(_, first)] = document.hidden_comments_in(&place)[..] else { panic!("{label}: one comment") };
            let held = comment_text(&document, &place, first);
            assert_eq!(marked.replace(COMMENT, ""), plain, "{label}");
            // Typed on both sides of the mark: the comment stays between and keeps its text.
            let edited = format!("앞{}뒤", marked.replace(COMMENT, &format!("{COMMENT}가")));
            assert_eq!(document.replace_story_overlap_text(story, &marked, &edited), Ok(true), "{label}");
            assert_eq!(document.story_overlap_text(story).unwrap(), edited, "{label}");
            let [(_, control)] = document.hidden_comments_in(&place)[..] else { panic!("{label}: one comment") };
            assert_eq!(comment_text(&document, &place, control), held, "{label}");
            // A 글자 겹치기 after it keeps its own mark, in order.
            let end = document.story_paragraph_text(story).unwrap().len();
            document.insert_story_char_overlap(story, end..end, "12", 1, -3, false).unwrap();
            let both = document.story_overlap_text(story).unwrap();
            assert_eq!(both, format!("{edited}{OVERLAP}"), "{label}");
            let typed = format!("{both}끝");
            assert_eq!(document.replace_story_overlap_text(story, &both, &typed), Ok(true), "{label}");
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = reopen(&document, format);
                assert_eq!(reopened.story_overlap_text(story).unwrap(), typed, "{label} {format:?}");
                let [(_, control)] = reopened.hidden_comments_in(&place)[..] else { panic!("{label} {format:?}") };
                assert_eq!(comment_text(&reopened, &place, control), held, "{label} {format:?}");
            }
            // A mark cannot be typed; taking the comment's mark out takes the comment away only.
            assert!(document.replace_story_overlap_text(story, &typed, &format!("{typed}{COMMENT}")).is_err(), "{label}");
            let without = typed.replace(COMMENT, "");
            assert_eq!(document.replace_story_overlap_text(story, &typed, &without), Ok(true), "{label}");
            assert!(document.hidden_comments_in(&place).is_empty(), "{label}");
            assert_eq!(document.story_overlap_text(story).unwrap(), without, "{label}");
            assert_eq!(document.story_char_overlaps(story).len(), 1, "{label}");
        }
        // Hangul's 각주 ` 주` and 미주 ` 미`, each with a 숨은 설명: the number is no mark.
        for (label, bytes) in [("hwp", NOTES_HWP), ("hwpx", NOTES_HWPX)] {
            let mut document = open_document(bytes).unwrap();
            for kind in [BodyNoteKind::Footnote, BodyNoteKind::Endnote] {
                let place = note(&document, kind);
                let CommentParagraph::Story(story) = place.clone() else { unreachable!() };
                let marked = document.story_overlap_text(story).unwrap();
                assert_eq!(marked.replace(COMMENT, ""), document.story_paragraph_text(story).unwrap(), "{label} {kind:?}");
                assert_eq!(marked.matches(COMMENT).count(), 1, "{label} {kind:?}");
                assert!(document.replace_story_overlap_text(story, &marked, &format!("X{marked}")).is_err(), "{label} {kind:?}: not before the number");
                let edited = format!("{marked}끝");
                assert_eq!(document.replace_story_overlap_text(story, &marked, &edited), Ok(true), "{label} {kind:?}");
                for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                    let reopened = reopen(&document, format);
                    assert_eq!(reopened.story_overlap_text(story).unwrap(), edited, "{label} {kind:?} {format:?}");
                    let [(_, control)] = reopened.hidden_comments_in(&place)[..] else { panic!("{label} {kind:?} {format:?}") };
                    assert_eq!(comment_text(&reopened, &place, control), "설명", "{label} {kind:?} {format:?}");
                }
            }
        }
    }

    /// Hangul 2024 saved these (12-18, a private COM instance): a 머리말 `첫째`, `둘` + 숨은 설명
    /// `설명` + `끝` in two paragraphs, and a 각주 ` 주`, `둘` + 숨은 설명 `설명`; after `CloseEx`
    /// its caret stood right after the comment in the second paragraph (list 2, para 1, pos 9).
    /// Jueony's box shows every paragraph, a line each, with the comment's mark; typing on each
    /// line keeps the comment, which still opens, takes its screen's text and goes with its mark.
    #[test]
    fn a_header_or_note_of_several_paragraphs_shows_its_comments_in_the_box() {
        use crate::HIDDEN_COMMENT_MARK as COMMENT;
        const HEADER2_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-hidden-comment-header2.hwp");
        const HEADER2_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-hidden-comment-header2.hwpx");
        const NOTES2_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-hidden-comment-notes2.hwp");
        const NOTES2_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-hidden-comment-notes2.hwpx");
        let second = |place: &CommentParagraph| match place {
            CommentParagraph::Story(StoryParagraph::HeaderFooter { owner, .. }) => StoryParagraph::HeaderFooter { owner: *owner, paragraph: 1 },
            CommentParagraph::Story(StoryParagraph::Note(note)) => StoryParagraph::Note(BodyNoteAddress { paragraph: 1, ..*note }),
            _ => unreachable!(),
        };
        let cases: [(&str, &[u8], bool); 4] = [
            ("header hwp", HEADER2_HWP, true), ("header hwpx", HEADER2_HWPX, true),
            ("note hwp", NOTES2_HWP, false), ("note hwpx", NOTES2_HWPX, false),
        ];
        for (label, bytes, is_header) in cases {
            let mut document = open_document(bytes).unwrap();
            let first = if is_header { header(&document) } else { note(&document, BodyNoteKind::Footnote) };
            let CommentParagraph::Story(story) = first.clone() else { unreachable!() };
            let later = second(&first);
            let marked = document.story_overlap_text(story).unwrap();
            // The note's first line is its text past the number, as the one-paragraph box shows it.
            let head = document.story_paragraph_text(story).unwrap().to_owned();
            let head = head.as_str();
            assert_eq!(head.trim(), if is_header { "첫째" } else { "주" }, "{label}");
            let tail = if is_header { format!("둘{COMMENT}끝") } else { format!("둘{COMMENT}") };
            assert_eq!(marked, format!("{head}\n{tail}"), "{label}");
            assert!(document.story_overlap_text(later).is_err(), "{label}: a later paragraph is no box of its own");
            let place = CommentParagraph::Story(later);
            let [(at, control)] = document.hidden_comments_in(&place)[..] else { panic!("{label}: one comment") };
            assert_eq!(at, "둘".len(), "{label}");
            assert_eq!(comment_text(&document, &place, control), "설명", "{label}");
            // A mark typed, or a mark taken out with a line break, is refused and changes nothing
            // (a line more or fewer alone splits or joins paragraphs, 12-18).
            assert!(document.replace_story_overlap_text(story, &marked, &format!("{marked}\n{COMMENT}")).is_err(), "{label}");
            assert!(document.replace_story_overlap_text(story, &marked, &marked.replacen(&format!("\n{tail}"), "", 1)).is_err(), "{label}");
            assert!(document.replace_story_overlap_text(story, &marked, &format!("{head}{COMMENT}\n{tail}")).is_err(), "{label}");
            assert_eq!(document.story_overlap_text(story).unwrap(), marked, "{label}");
            // Typed on both lines and on both sides of the mark: one edit, the comment kept.
            let edited = format!("{head}A\nB{}", tail.replace(COMMENT, &format!("{COMMENT}X")));
            assert_eq!(document.replace_story_overlap_text(story, &marked, &edited), Ok(true), "{label}");
            assert_eq!(document.story_overlap_text(story).unwrap(), edited, "{label}");
            let [(at, control)] = document.hidden_comments_in(&place)[..] else { panic!("{label}: still one comment") };
            assert_eq!(at, "B둘".len(), "{label}");
            assert_eq!(comment_text(&document, &place, control), "설명", "{label}");
            // Its screen opens and what was edited there goes back in.
            let screen_story = document.hidden_comment_story_in(&place, control).unwrap();
            let mut screen = open_document(&screen_story).unwrap();
            let last = screen.inner.core.document().sections[0].paragraphs.len() - 1;
            screen.inner.core.insert_text_native(0, last, 0, "새 ").unwrap();
            let format = if screen_story.starts_with(b"PK") { DocumentFormat::Hwpx } else { DocumentFormat::Hwp };
            document.set_hidden_comment_story_in(&place, control, &screen.encode(format).unwrap()).unwrap();
            assert_eq!(comment_text(&document, &place, control), "새 설명", "{label}");
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = reopen(&document, format);
                let first = if is_header { header(&reopened) } else { note(&reopened, BodyNoteKind::Footnote) };
                let CommentParagraph::Story(story) = first.clone() else { unreachable!() };
                assert_eq!(reopened.story_overlap_text(story).unwrap(), edited, "{label} {format:?}");
                let place = CommentParagraph::Story(second(&first));
                let [(_, control)] = reopened.hidden_comments_in(&place)[..] else { panic!("{label} {format:?}") };
                assert_eq!(comment_text(&reopened, &place, control), "새 설명", "{label} {format:?}");
            }
            // Taking the mark out takes the comment away; the lines stay.
            let without = edited.replace(COMMENT, "");
            assert_eq!(document.replace_story_overlap_text(story, &edited, &without), Ok(true), "{label}");
            assert!(document.hidden_comments_in(&place).is_empty(), "{label}");
            assert!(document.story_overlap_text(story).is_err(), "{label}: no mark is left");
        }
        // A new comment in the second paragraph of a 머리말 Jueony made shows the same way.
        let mut document = crate::new_document(crate::NewDocument::default()).unwrap();
        let owner = document.create_header_footer(0, HeaderFooterKind::Header, crate::HeaderFooterPages::All).unwrap();
        document.replace_header_footer_text(owner, 0..0, "첫째둘").unwrap();
        document.inner.core.split_paragraph_in_header_footer_native(0, true, 0, 0, 2, None).unwrap();
        let later = StoryParagraph::HeaderFooter { owner, paragraph: 1 };
        document.insert_hidden_comment_in(&CommentParagraph::Story(later), "둘".len()).unwrap();
        let story = StoryParagraph::HeaderFooter { owner, paragraph: 0 };
        assert_eq!(document.story_overlap_text(story).unwrap(), format!("첫째\n둘{COMMENT}"));
    }

    /// A new comment in a merged cell (named by its first row and column) and after the text of a
    /// cell paragraph: it goes where the caret is.
    #[test]
    fn a_comment_goes_into_a_merged_cell_at_the_caret() {
        let mut document = crate::new_document(crate::NewDocument::default()).unwrap();
        let body = BodyParagraph { section: 0, paragraph: 0 };
        let table = document.insert_table_with_width(crate::TextPosition { paragraph: body, byte: 0 }, 2, 3, crate::PageLength(41954)).unwrap().table;
        document.merge_table_cells(table, (0, 0), (0, 1)).unwrap();
        let cell = CommentParagraph::Story(StoryParagraph::Cell(CellParagraph { table, row: 0, column: 0, paragraph: 0 }));
        let control = document.insert_hidden_comment_in(&cell, 0).unwrap();
        assert_eq!(document.hidden_comments_in(&cell), vec![(0, control)]);
        let column = CommentParagraph::Story(StoryParagraph::Cell(CellParagraph { table, row: 0, column: 1, paragraph: 0 }));
        assert!(document.insert_hidden_comment_in(&column, 0).is_err(), "a merged cell is named by its first column");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = reopen(&document, format);
            assert_eq!(reopened.hidden_comments_in(&cell).len(), 1, "{format:?}");
        }
    }

    /// A cell of a table inside a table cell holding a comment (Hangul saved `안` + 숨은 설명
    /// `설명`) takes typing: at the comment's place the text goes after it, as in a direct cell;
    /// in front of it the comment moves on; a selection over it is refused. It stays through saving.
    #[test]
    fn a_nested_cell_holding_a_comment_takes_typing_after_it() {
        let mut document = open_document(NESTED_HWPX).unwrap();
        let place = nested_cell(&document);
        let CommentParagraph::NestedCell(address) = place.clone() else { unreachable!() };
        assert_eq!(document.nested_cell_text(&address), Ok("안"));
        let at = "안".len();
        assert_eq!(document.type_nested_cell_text(&address, at..at, "X"), Ok(at + 1));
        assert_eq!(document.nested_cell_text(&address), Ok("안X"));
        let [(byte, control)] = document.hidden_comments_in(&place)[..] else { panic!("one comment") };
        assert_eq!(byte, at, "the comment stays in front of X");
        assert_eq!(document.type_nested_cell_text(&address, 0..0, "A"), Ok(1));
        assert_eq!(document.hidden_comments_in(&place), vec![("A안".len(), control)]);
        assert!(document.type_nested_cell_text(&address, 1.."A안X".len(), "z").is_err(), "a selection over the comment");
        // Backspace right before it takes the letter; the comment moves on.
        assert_eq!(document.type_nested_cell_text(&address, 1.."A안".len(), ""), Ok(1));
        assert_eq!(document.nested_cell_text(&address), Ok("AX"));
        assert_eq!(document.hidden_comments_in(&place), vec![(1, control)]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = reopen(&document, format);
            assert_eq!(reopened.nested_cell_text(&address), Ok("AX"), "{format:?}");
            assert_eq!(comment_text(&reopened, &place, control), "설명", "{format:?}");
        }
        // The view takes the caret there too.
        let (outer, inner) = (address.path[0], address.path[1]);
        let root = crate::TableAddress { anchor: address.anchor, control: outer.control };
        let owners = [crate::NestedTableOwner { row: outer.row, column: outer.column, paragraph: outer.paragraph, control: inner.control }];
        assert_eq!(document.cell_paragraph_text_at(root, &owners, inner.row, inner.column, inner.paragraph), Ok("AX"));
    }

    /// Hangul 2024 saved this (12-18, a private COM instance): `앞 ` and a 글자처럼 text box
    /// holding `상자`, a 숨은 설명 `설명` and `끝`, typed after `CloseEx` left the caret in the box
    /// right after the comment (list 2, pos 2 + 8). The box is chosen with its caret and takes
    /// typing beside the comment as a cell does.
    #[test]
    fn a_text_box_holding_a_comment_takes_typing_beside_it() {
        const BOX_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-hidden-comment-textbox.hwp");
        const BOX_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-hidden-comment-textbox.hwpx");
        for (label, bytes) in [("hwp", BOX_HWP), ("hwpx", BOX_HWPX)] {
            let mut document = open_document(bytes).unwrap();
            let (anchor, control) = find(&document, |control| matches!(control, Control::Shape(shape) if shape.drawing().is_some_and(|drawing| drawing.text_box.is_some())));
            let owner = crate::BodyObjectAddress { anchor, control };
            let place = CommentParagraph::Story(StoryParagraph::TextBox { owner, paragraph: 0 });
            assert_eq!(document.body_text_box_text(owner, 0), Ok("상자끝"), "{label}");
            let at = "상자".len();
            let [(byte, comment)] = document.hidden_comments_in(&place)[..] else { panic!("{label}: one comment") };
            assert_eq!(byte, at, "{label}");
            assert_eq!(comment_text(&document, &place, comment), "설명", "{label}");
            let layout = document.layout(crate::PageRange(0..1)).unwrap();
            assert!(layout.pages[0].text_boxes.iter().any(|item| item.owner == owner && item.restorable_selection), "{label}: chosen with its caret");
            // At the comment's place the text goes after it; at the start the comment moves on.
            assert_eq!(document.replace_body_text_box_text(owner, 0, at..at, "X"), Ok(true), "{label}");
            assert_eq!(document.body_text_box_text(owner, 0), Ok("상자X끝"), "{label}");
            assert_eq!(document.hidden_comments_in(&place), vec![(at, comment)], "{label}");
            assert_eq!(document.replace_body_text_box_text(owner, 0, 0..0, "A"), Ok(true), "{label}");
            let at = "A상자".len();
            assert_eq!(document.hidden_comments_in(&place), vec![(at, comment)], "{label}");
            assert!(document.replace_body_text_box_text(owner, 0, 1..at + 1, "z").is_err(), "{label}: a selection over the comment");
            assert_eq!(document.replace_body_text_box_text(owner, 0, at..at + 1, ""), Ok(true), "{label}: Delete after it");
            assert_eq!(document.body_text_box_text(owner, 0), Ok("A상자끝"), "{label}");
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = reopen(&document, format);
                assert_eq!(reopened.body_text_box_text(owner, 0), Ok("A상자끝"), "{label} {format:?}");
                assert_eq!(reopened.hidden_comments_in(&place), vec![(at, comment)], "{label} {format:?}");
                assert_eq!(comment_text(&reopened, &place, comment), "설명", "{label} {format:?}");
            }
        }
        // A comment Jueony put in a plain box keeps it chosen and typed in.
        let mut document = open_document(TEXT_BOX).unwrap();
        let (anchor, control) = find(&document, |control| matches!(control, Control::Shape(shape) if shape.drawing().is_some_and(|drawing| drawing.text_box.is_some())));
        let owner = crate::BodyObjectAddress { anchor, control };
        let place = CommentParagraph::Story(StoryParagraph::TextBox { owner, paragraph: 0 });
        let text = document.body_text_box_text(owner, 0).unwrap().to_owned();
        let end = text.len();
        document.insert_hidden_comment_in(&place, end).unwrap();
        assert_eq!(document.replace_body_text_box_text(owner, 0, end..end, "끝"), Ok(true));
        assert_eq!(document.body_text_box_text(owner, 0).unwrap(), format!("{text}끝"));
        assert_eq!(document.hidden_comments_in(&place).len(), 1);
        assert_eq!(document.hidden_comments_in(&place)[0].0, end);
    }

    /// A 머리말 or 각주 holding another 조판 부호 beside a 숨은 설명 (Hangul 2024's own 날짜 코드 of
    /// 12-13 in a 머리말 and a 각주) opens in the box with a
    /// [`crate::CONTROL_MARK`] where that one begins and another where the field ends: text typed
    /// on either side of each stays on that side (right before the end it goes into the field), the
    /// field keeps its own text, and both go through saving. Enter splits the paragraph beside them
    /// but not inside the field. The marks cannot be typed or taken out.
    #[test]
    fn a_header_or_note_with_another_control_beside_a_comment_opens_in_the_box() {
        use crate::{CONTROL_MARK as FIXED, HIDDEN_COMMENT_MARK as COMMENT};
        const DATE_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-date-code-places.hwp");
        const DATE_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-date-code-places.hwpx");
        let field_text = |document: &Document, story: StoryParagraph| -> Vec<String> {
            let (_, _, paragraph) = super::super::char_overlap_story::resolve(&document.inner.core, story).unwrap();
            let chars: Vec<char> = paragraph.text.chars().collect();
            paragraph.field_ranges.iter().map(|range| chars[range.start_char_idx..range.end_char_idx].iter().collect()).collect()
        };
        for (label, bytes) in [("hwp", DATE_HWP), ("hwpx", DATE_HWPX)] {
            let mut document = open_document(bytes).unwrap();
            for place in [header(&document), note(&document, BodyNoteKind::Footnote)] {
                let CommentParagraph::Story(story) = place.clone() else { unreachable!() };
                assert!(document.story_overlap_text(story).is_err(), "{label} {story:?}: a date code alone keeps its own box");
                let fields = field_text(&document, story);
                assert_eq!(fields, ["2026년 12월 13일"], "{label} {story:?}");
                let end = document.story_paragraph_text(story).unwrap().len();
                document.insert_hidden_comment_in(&place, end).unwrap();
                let marked = document.story_overlap_text(story).unwrap();
                assert_eq!(marked.matches(FIXED).count(), 2, "{label} {story:?}: {marked:?}");
                assert!(marked.contains(&format!("{FIXED}2026년 12월 13일{FIXED}")), "{label} {story:?}: {marked:?}");
                assert!(marked.ends_with(COMMENT), "{label} {story:?}: {marked:?}");
                // Typed right before the field's mark, right after it (into the field, as its text
                // follows), right before its end (into the field) and after it, and before and
                // after the comment.
                let edited = marked.replacen(&format!("{FIXED}2026"), &format!("X{FIXED}Y2026"), 1)
                    .replacen(&format!("13일{FIXED}"), &format!("13일Z{FIXED}W"), 1)
                    .replacen(COMMENT, &format!("가{COMMENT}나"), 1);
                assert_eq!(document.replace_story_overlap_text(story, &marked, &edited), Ok(true), "{label} {story:?}");
                assert_eq!(document.story_overlap_text(story).unwrap(), edited, "{label} {story:?}");
                assert_eq!(field_text(&document, story), ["Y2026년 12월 13일Z"], "{label} {story:?}: X and W stay out of the field");
                // Hangul's HWPX date codes carry field data HWP cannot hold (as in field_input's test).
                let formats: &[DocumentFormat] = if label == "hwp" { &[DocumentFormat::Hwp, DocumentFormat::Hwpx] } else { &[DocumentFormat::Hwpx] };
                for &format in formats {
                    let reopened = reopen(&document, format);
                    assert_eq!(reopened.story_overlap_text(story).unwrap(), edited, "{label} {story:?} {format:?}");
                    assert_eq!(field_text(&reopened, story), ["Y2026년 12월 13일Z"], "{label} {story:?} {format:?}");
                    let [(_, control)] = reopened.hidden_comments_in(&place)[..] else { panic!("{label} {story:?} {format:?}") };
                    assert_eq!(comment_text(&reopened, &place, control), "", "{label} {story:?} {format:?}");
                }
                // The marks cannot be typed or taken out; letters around them can.
                assert!(document.replace_story_overlap_text(story, &edited, &format!("{edited}{FIXED}")).is_err(), "{label}");
                assert!(document.replace_story_overlap_text(story, &edited, &edited.replacen(FIXED, "", 1)).is_err(), "{label}");
                // Enter inside the field splits the paragraph and the field goes on into the next
                // (12-19: Hangul splits a 누름틀 so, engine patch `-zzzzzj`); joining closes it again.
                let inside = edited.replacen("12월", "12월\n", 1);
                assert_eq!(document.replace_story_overlap_text(story, &edited, &inside), Ok(true), "{label} {story:?}");
                assert_eq!(document.story_overlap_text(story).unwrap(), inside, "{label} {story:?}");
                assert!(field_text(&document, story).is_empty(), "{label} {story:?}: the field spans two paragraphs");
                for &format in formats {
                    assert_eq!(reopen(&document, format).story_overlap_text(story).unwrap(), inside, "{label} {story:?} {format:?}");
                }
                assert_eq!(document.replace_story_overlap_text(story, &inside, &edited), Ok(true), "{label} {story:?}");
                assert_eq!(document.story_overlap_text(story).unwrap(), edited, "{label} {story:?}");
                assert_eq!(field_text(&document, story), ["Y2026년 12월 13일Z"], "{label} {story:?}: one paragraph's field again");
                // Right after its end it splits the paragraph there, the field staying whole in
                // the first, and taking the break out joins them.
                let split = edited.replacen(&format!("Z{FIXED}W"), &format!("Z{FIXED}\nW"), 1);
                assert_eq!(document.replace_story_overlap_text(story, &edited, &split), Ok(true), "{label} {story:?}");
                assert_eq!(document.story_overlap_text(story).unwrap(), split, "{label} {story:?}");
                assert_eq!(field_text(&document, story), ["Y2026년 12월 13일Z"], "{label} {story:?}");
                for &format in formats {
                    assert_eq!(reopen(&document, format).story_overlap_text(story).unwrap(), split, "{label} {story:?} {format:?}");
                }
                // Enter right before the field's mark carries the whole field down.
                let down = split.replacen(&format!("X{FIXED}"), &format!("X\n{FIXED}"), 1);
                assert_eq!(document.replace_story_overlap_text(story, &split, &down), Ok(true), "{label} {story:?}");
                assert_eq!(document.story_overlap_text(story).unwrap(), down, "{label} {story:?}");
                assert_eq!(document.replace_story_overlap_text(story, &down, &edited), Ok(true), "{label} {story:?}");
                assert_eq!(document.story_overlap_text(story).unwrap(), edited, "{label} {story:?}");
                assert_eq!(field_text(&document, story), ["Y2026년 12월 13일Z"], "{label} {story:?}");
                let fewer = edited.replacen(&format!("X{FIXED}"), &FIXED.to_string(), 1);
                assert_eq!(document.replace_story_overlap_text(story, &edited, &fewer), Ok(true), "{label} {story:?}");
                assert_eq!(document.story_overlap_text(story).unwrap(), fewer, "{label} {story:?}");
                // Taking the comment's mark out leaves the date code's own box.
                let without = fewer.replacen(COMMENT, "", 1);
                assert_eq!(document.replace_story_overlap_text(story, &fewer, &without), Ok(true), "{label} {story:?}");
                assert!(document.story_overlap_text(story).is_err(), "{label} {story:?}");
                assert_eq!(field_text(&document, story), ["Y2026년 12월 13일Z"], "{label} {story:?}");
            }
        }
        // A 쪽 번호 that ends the paragraph, as the 머리말 마당 leaves it once saved, stands on its
        // own blank: the box shows it as a mark and text goes on both sides.
        let mut made = crate::new_document(crate::NewDocument::default()).unwrap();
        made.create_header_footer_from_template(0, HeaderFooterKind::Header, crate::HeaderFooterPages::All, crate::HeaderFooterTemplate::PageNumberCenter).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut document = reopen(&made, format);
            let place = header(&document);
            let CommentParagraph::Story(story) = place.clone() else { unreachable!() };
            let end = document.story_paragraph_text(story).unwrap().len();
            document.insert_hidden_comment_in(&place, end).unwrap();
            let marked = document.story_overlap_text(story).unwrap();
            assert_eq!(marked, format!("{FIXED}{COMMENT}"), "{format:?}");
            let edited = format!("- {FIXED} -{COMMENT}");
            assert_eq!(document.replace_story_overlap_text(story, &marked, &edited), Ok(true), "{format:?}");
            for again in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                assert_eq!(reopen(&document, again).story_overlap_text(story).unwrap(), edited, "{format:?} {again:?}");
            }
        }
    }

    /// Hangul 2024 saved these (12-19, a private COM instance running `InsertPageNum` in a 머리말):
    /// a 쪽 번호 alone, after `쪽 `, before a blank (`앞`, the number, ` `) and after two blanks.
    /// Hangul writes no letter after the number (HWPX `hp:autoNum` and an empty `hp:t`); the core
    /// reads a blank as its place, so a number ending the paragraph stands on its own blank, the
    /// last letter. With a 숨은 설명 put after it each opens in the box with ▣ for the number,
    /// takes text on both sides of it, splits and joins beside it, and stays through saving.
    #[test]
    fn a_page_number_ending_a_header_opens_in_the_box() {
        use crate::{CONTROL_MARK as FIXED, HIDDEN_COMMENT_MARK as COMMENT};
        let cases: [(&str, &[u8], &str, &str); 8] = [
            ("only hwp", include_bytes!("../../tests/fixtures/hangul-header-page-number-only.hwp"), "", ""),
            ("only hwpx", include_bytes!("../../tests/fixtures/hangul-header-page-number-only.hwpx"), "", ""),
            ("blank hwp", include_bytes!("../../tests/fixtures/hangul-header-page-number-blank.hwp"), "쪽 ", ""),
            ("blank hwpx", include_bytes!("../../tests/fixtures/hangul-header-page-number-blank.hwpx"), "쪽 ", ""),
            ("after hwp", include_bytes!("../../tests/fixtures/hangul-header-page-number-after.hwp"), "앞", " "),
            ("after hwpx", include_bytes!("../../tests/fixtures/hangul-header-page-number-after.hwpx"), "앞", " "),
            ("two blanks hwp", include_bytes!("../../tests/fixtures/hangul-header-page-number-2blank.hwp"), "  ", ""),
            ("two blanks hwpx", include_bytes!("../../tests/fixtures/hangul-header-page-number-2blank.hwpx"), "  ", ""),
        ];
        for (label, bytes, front, back) in cases {
            let mut document = open_document(bytes).unwrap();
            let place = header(&document);
            let CommentParagraph::Story(story) = place.clone() else { unreachable!() };
            assert_eq!(document.story_paragraph_text(story).unwrap(), format!("{front} {back}"), "{label}: the number's own blank");
            let end = document.story_paragraph_text(story).unwrap().len();
            document.insert_hidden_comment_in(&place, end).unwrap();
            let marked = document.story_overlap_text(story).unwrap();
            assert_eq!(marked, format!("{front}{FIXED}{back}{COMMENT}"), "{label}");
            let edited = format!("가{front}나{FIXED}다{back}{COMMENT}라");
            assert_eq!(document.replace_story_overlap_text(story, &marked, &edited), Ok(true), "{label}");
            assert_eq!(document.story_overlap_text(story).unwrap(), edited, "{label}");
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = reopen(&document, format);
                assert_eq!(reopened.story_overlap_text(story).unwrap(), edited, "{label} {format:?}");
                let layout = reopened.layout(crate::PageRange(0..1)).unwrap();
                let shown: String = layout.pages[0].text.iter().map(|run| run.text.as_str()).collect();
                assert!(shown.contains('1'), "{label} {format:?}: the page number is drawn: {shown:?}");
            }
            // Enter on either side of the number: it stays on its side; the break taken out
            // joins the paragraphs again.
            for split in [format!("가{front}나\n{FIXED}다{back}{COMMENT}라"), format!("가{front}나{FIXED}\n다{back}{COMMENT}라")] {
                assert_eq!(document.replace_story_overlap_text(story, &edited, &split), Ok(true), "{label} {split:?}");
                assert_eq!(document.story_overlap_text(story).unwrap(), split, "{label}");
                for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                    assert_eq!(reopen(&document, format).story_overlap_text(story).unwrap(), split, "{label} {split:?} {format:?}");
                }
                assert_eq!(document.replace_story_overlap_text(story, &split, &edited), Ok(true), "{label} {split:?}");
                assert_eq!(document.story_overlap_text(story).unwrap(), edited, "{label}");
            }
            // The number at the end of a line: Enter right after it, then the line joined back.
            let tail = format!("가{front}나{FIXED}\n{COMMENT}라");
            let shorter = format!("가{front}나{FIXED}{COMMENT}라");
            assert_eq!(document.replace_story_overlap_text(story, &edited, &shorter), Ok(true), "{label}");
            assert_eq!(document.replace_story_overlap_text(story, &shorter, &tail), Ok(true), "{label}");
            assert_eq!(document.replace_story_overlap_text(story, &tail, &shorter), Ok(true), "{label}");
            assert_eq!(document.story_overlap_text(story).unwrap(), shorter, "{label}");
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                assert_eq!(reopen(&document, format).story_overlap_text(story).unwrap(), shorter, "{label} {format:?}");
            }
        }
    }

    /// Hangul 2024 (12-18, a private COM instance): Enter right after a 머리말's 숨은 설명 splits
    /// the paragraph there, the comment staying at the end of the first (`앞` + 설명 / `뒤`). The
    /// box's Enter does the same, and a line break taken out joins the paragraphs again; each is
    /// one edit and stays through saving. A note keeps its number first.
    #[test]
    fn enter_in_a_header_or_note_box_splits_and_joins_paragraphs() {
        use crate::HIDDEN_COMMENT_MARK as COMMENT;
        const ENTER_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-hidden-comment-header-enter.hwpx");
        const ENTER_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-hidden-comment-header-enter.hwp");
        for bytes in [ENTER_HWPX, ENTER_HWP] {
            let document = open_document(bytes).unwrap();
            let CommentParagraph::Story(story) = header(&document) else { unreachable!() };
            assert_eq!(document.story_overlap_text(story).unwrap(), format!("앞{COMMENT}\n뒤"), "Hangul's split");
        }
        // One paragraph `머리` + 설명: Enter after the mark, then `뒤`.
        let mut document = open_document(HEADER_HWPX).unwrap();
        let place = header(&document);
        let CommentParagraph::Story(story) = place.clone() else { unreachable!() };
        let StoryParagraph::HeaderFooter { owner, .. } = story else { unreachable!() };
        let marked = document.story_overlap_text(story).unwrap();
        assert_eq!(marked, format!("머리{COMMENT}"));
        let split = format!("머리{COMMENT}\n뒤");
        assert_eq!(document.replace_story_overlap_text(story, &marked, &split), Ok(true));
        assert_eq!(document.story_overlap_text(story).unwrap(), split);
        let [(at, control)] = document.hidden_comments_in(&place)[..] else { panic!("the comment stays in the first") };
        assert_eq!(at, "머리".len());
        let second = StoryParagraph::HeaderFooter { owner, paragraph: 1 };
        assert_eq!(document.story_paragraph_text(second), Ok("뒤"));
        assert!(document.hidden_comments_in(&CommentParagraph::Story(second)).is_empty());
        // Enter in front of the mark carries it into the new paragraph; two at once too.
        let moved = format!("머\n리{COMMENT}\n\n뒤");
        assert_eq!(document.replace_story_overlap_text(story, &split, &moved), Ok(true));
        assert_eq!(document.story_overlap_text(story).unwrap(), moved);
        assert_eq!(document.hidden_comments_in(&CommentParagraph::Story(second)), vec![("리".len(), control)]);
        assert_eq!(comment_text(&document, &CommentParagraph::Story(second), control), "설명");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = reopen(&document, format);
            assert_eq!(reopened.story_overlap_text(story).unwrap(), moved, "{format:?}");
        }
        // Taking the line breaks out joins them back into one paragraph.
        let joined = format!("머리{COMMENT}뒤");
        assert_eq!(document.replace_story_overlap_text(story, &moved, &joined), Ok(true));
        assert_eq!(document.story_overlap_text(story).unwrap(), joined);
        assert_eq!(document.hidden_comments_in(&place), vec![("머리".len(), control)]);
        assert!(document.story_paragraph_text(second).is_err(), "one paragraph again");
        assert_eq!(comment_text(&document, &place, control), "설명");

        // A note of two paragraphs: Enter after the comment, and nothing before the number.
        for bytes in [include_bytes!("../../tests/fixtures/hangul-hidden-comment-notes2.hwpx").as_slice(),
            include_bytes!("../../tests/fixtures/hangul-hidden-comment-notes2.hwp").as_slice()]
        {
            let mut document = open_document(bytes).unwrap();
            let CommentParagraph::Story(story) = note(&document, BodyNoteKind::Footnote) else { unreachable!() };
            let marked = document.story_overlap_text(story).unwrap();
            assert!(document.replace_story_overlap_text(story, &marked, &format!("\n{marked}")).is_err(), "not before the number");
            let split = format!("{marked}\n셋");
            assert_eq!(document.replace_story_overlap_text(story, &marked, &split), Ok(true));
            assert_eq!(document.story_overlap_text(story).unwrap(), split);
            let joined = split.replacen('\n', "", 1);
            assert_eq!(document.replace_story_overlap_text(story, &split, &joined), Ok(true));
            assert_eq!(document.story_overlap_text(story).unwrap(), joined);
            let first = note(&document, BodyNoteKind::Footnote);
            let [(_, control)] = document.hidden_comments_in(&first)[..] else { panic!("the comment joined into the first") };
            assert_eq!(comment_text(&document, &first, control), "설명");
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                assert_eq!(reopen(&document, format).story_overlap_text(story).unwrap(), joined, "{format:?}");
            }
        }
    }

    /// The story paragraph `story` as the engine holds it.
    fn story_paragraph(document: &Document, story: StoryParagraph) -> ::rhwp::model::paragraph::Paragraph {
        super::super::char_overlap_story::resolve(&document.inner.core, story).unwrap().2.clone()
    }

    /// The text of each field of `paragraph` that begins and ends there.
    fn fields_of(paragraph: &::rhwp::model::paragraph::Paragraph) -> Vec<String> {
        let chars: Vec<char> = paragraph.text.chars().collect();
        paragraph.field_ranges.iter().map(|range| chars[range.start_char_idx..range.end_char_idx].iter().collect()).collect()
    }

    /// The header paragraph `story` in the document's own model, to be changed in place.
    fn header_paragraph_mut(document: &mut Document, story: StoryParagraph) -> &mut ::rhwp::model::paragraph::Paragraph {
        let StoryParagraph::HeaderFooter { owner, paragraph } = story else { unreachable!() };
        let host = &mut document.inner.core.document_mut().sections[owner.anchor.section].paragraphs[owner.anchor.paragraph];
        match &mut host.controls[owner.control] {
            Control::Header(header) => &mut header.paragraphs[paragraph],
            Control::Footer(footer) => &mut footer.paragraphs[paragraph],
            _ => unreachable!(),
        }
    }

    /// Wraps the one field of `paragraph` in a second of its kind (another id) that begins and
    /// ends at the same letters: its begin right before the first's, its end right after the
    /// first's end, as a 누름틀 holding a 날짜 코드 and nothing else.
    fn nest_field(paragraph: &mut ::rhwp::model::paragraph::Paragraph) {
        let range = paragraph.field_ranges[0].clone();
        let Control::Field(field) = paragraph.controls[range.control_idx].clone() else { panic!("a field") };
        let mut outer = field;
        outer.field_id = outer.field_id.wrapping_add(7);
        let old = paragraph.char_offsets.clone();
        let begin_unit = old[range.start_char_idx] - 8;
        let end_unit = old.get(range.end_char_idx).copied().unwrap_or(paragraph.char_count - 1);
        if paragraph.ctrl_data_records.len() >= range.control_idx {
            paragraph.ctrl_data_records.insert(range.control_idx, None);
        }
        paragraph.controls.insert(range.control_idx, Control::Field(outer));
        for other in &mut paragraph.field_ranges {
            if other.control_idx >= range.control_idx {
                other.control_idx += 1;
            }
        }
        paragraph.field_ranges.push(::rhwp::model::paragraph::FieldRange {
            control_idx: range.control_idx,
            inner_slot_count: range.inner_slot_count + 1,
            end_field_id: 0,
            ..range
        });
        let shift = |unit: u32| unit + if unit >= end_unit { 16 } else if unit >= begin_unit { 8 } else { 0 };
        for (index, offset) in paragraph.char_offsets.iter_mut().enumerate() {
            *offset += if index >= range.end_char_idx { 16 } else if index >= range.start_char_idx { 8 } else { 0 };
        }
        for shape in &mut paragraph.char_shapes {
            if shape.start_pos > 0 {
                shape.start_pos = shift(shape.start_pos);
            }
        }
        for seg in &mut paragraph.line_segs {
            if seg.text_start > 0 {
                seg.text_start = shift(seg.text_start);
            }
        }
        paragraph.char_count += 16;
    }

    /// Hangul 2024 saved this (12-19, a private COM instance): a 누름틀 made by `CreateField`, `가나`
    /// typed in it, Enter (`BreakPara`) and `다라`. The field spans both paragraphs (its text
    /// `가나\n다라`): its begin and `가나` in the first, `다라` and its end in the second (HWPX
    /// `fieldEnd` there). The box's Enter inside a field makes the same, between the ends of two
    /// fields closing at one letter too, typing between those ends goes into the outer one, and
    /// joining the lines closes the field in one paragraph again.
    #[test]
    fn enter_inside_a_field_leaves_it_spanning_two_paragraphs() {
        use crate::{CONTROL_MARK as FIXED, HIDDEN_COMMENT_MARK as COMMENT};
        for bytes in [include_bytes!("../../tests/fixtures/hangul-field-enter.hwp").as_slice(),
            include_bytes!("../../tests/fixtures/hangul-field-enter.hwpx").as_slice()]
        {
            let document = open_document(bytes).unwrap();
            let body = &document.inner.core.document().sections[0].paragraphs;
            assert_eq!((body[0].text.as_str(), body[1].text.as_str()), ("가나", "다라"));
            assert!(body[0].controls.iter().any(|control| matches!(control, Control::Field(_))) && body[0].field_ranges.is_empty());
            assert_eq!(body[1].orphan_field_ends.iter().map(|end| end.char_idx).collect::<Vec<_>>(), [2]);
        }
        const DATE_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-date-code-places.hwp");
        let mut document = open_document(DATE_HWP).unwrap();
        let place = header(&document);
        let CommentParagraph::Story(story) = place.clone() else { unreachable!() };
        let end = document.story_paragraph_text(story).unwrap().len();
        document.insert_hidden_comment_in(&place, end).unwrap();
        nest_field(header_paragraph_mut(&mut document, story));
        let marked = document.story_overlap_text(story).unwrap();
        assert!(marked.contains(&format!("{FIXED}{FIXED}2026년 12월 13일{FIXED}{FIXED}{COMMENT}")), "{marked:?}");
        assert_eq!(fields_of(&story_paragraph(&document, story)), ["2026년 12월 13일", "2026년 12월 13일"]);
        // Typed between the two ends: into the outer field only.
        let between = marked.replacen(&format!("13일{FIXED}{FIXED}"), &format!("13일{FIXED}Q{FIXED}"), 1);
        assert_eq!(document.replace_story_overlap_text(story, &marked, &between), Ok(true));
        assert_eq!(document.story_overlap_text(story).unwrap(), between);
        assert_eq!(fields_of(&story_paragraph(&document, story)), ["2026년 12월 13일", "2026년 12월 13일Q"]);
        // Enter between the two ends: the inner field closes in the first paragraph, the outer
        // goes on into the second.
        let split = between.replacen(&format!("13일{FIXED}Q{FIXED}"), &format!("13일{FIXED}Q\n{FIXED}"), 1);
        assert_eq!(document.replace_story_overlap_text(story, &between, &split), Ok(true));
        assert_eq!(document.story_overlap_text(story).unwrap(), split);
        let first = story_paragraph(&document, story);
        let StoryParagraph::HeaderFooter { owner, .. } = story else { unreachable!() };
        let second = story_paragraph(&document, StoryParagraph::HeaderFooter { owner, paragraph: 1 });
        assert_eq!(fields_of(&first), ["2026년 12월 13일"]);
        assert_eq!(first.controls.iter().filter(|control| matches!(control, Control::Field(_))).count(), 2);
        assert_eq!(second.orphan_field_ends.iter().map(|end| end.char_idx).collect::<Vec<_>>(), [0]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = reopen(&document, format);
            assert_eq!(reopened.story_overlap_text(story).unwrap(), split, "{format:?}");
            assert_eq!(fields_of(&story_paragraph(&reopened, story)), ["2026년 12월 13일"], "{format:?}");
        }
        // Text typed in the second line before the end goes into the outer field; joining closes
        // it in one paragraph again.
        let typed = split.replacen(&format!("\n{FIXED}"), &format!("\nR{FIXED}"), 1);
        assert_eq!(document.replace_story_overlap_text(story, &split, &typed), Ok(true));
        let joined = typed.replacen('\n', "", 1);
        assert_eq!(document.replace_story_overlap_text(story, &typed, &joined), Ok(true));
        assert_eq!(document.story_overlap_text(story).unwrap(), joined);
        let one = story_paragraph(&document, story);
        assert!(one.orphan_field_ends.is_empty());
        assert_eq!(fields_of(&one), ["2026년 12월 13일", "2026년 12월 13일QR"]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = reopen(&document, format);
            assert_eq!(reopened.story_overlap_text(story).unwrap(), joined, "{format:?}");
            assert_eq!(fields_of(&story_paragraph(&reopened, story)), ["2026년 12월 13일", "2026년 12월 13일QR"], "{format:?}");
        }
    }

    /// Text boxes and table cells holding a 숨은 설명 split and join paragraphs in their box as
    /// 머리말 and notes do (Hangul 2024 types Enter in a box or cell with a comment as in the body):
    /// Enter after the mark leaves it in the first, Enter before it carries it down, taking the
    /// breaks out joins them back, and each stays through saving.
    #[test]
    fn enter_in_a_text_box_or_cell_box_splits_and_joins_paragraphs() {
        use crate::HIDDEN_COMMENT_MARK as COMMENT;
        const BOX_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-hidden-comment-textbox.hwp");
        const BOX_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-hidden-comment-textbox.hwpx");
        let cases: [(&str, &[u8], bool); 4] = [("box hwp", BOX_HWP, true), ("box hwpx", BOX_HWPX, true), ("cell hwp", CELL_HWP, false), ("cell hwpx", CELL_HWPX, false)];
        for (label, bytes, is_box) in cases {
            let mut document = open_document(bytes).unwrap();
            let story = if is_box {
                let (anchor, control) = find(&document, |control| matches!(control, Control::Shape(shape) if shape.drawing().is_some_and(|drawing| drawing.text_box.is_some())));
                StoryParagraph::TextBox { owner: crate::BodyObjectAddress { anchor, control }, paragraph: 0 }
            } else {
                let CommentParagraph::Story(story) = first_cell(&document) else { unreachable!() };
                story
            };
            let line = |index: usize| match story {
                StoryParagraph::TextBox { owner, .. } => StoryParagraph::TextBox { owner, paragraph: index },
                StoryParagraph::Cell(cell) => StoryParagraph::Cell(CellParagraph { paragraph: index, ..cell }),
                _ => unreachable!(),
            };
            let (front, back) = if is_box { ("상자", "끝") } else { ("칸", "뒤") };
            let marked = document.story_overlap_text(story).unwrap();
            assert_eq!(marked, format!("{front}{COMMENT}{back}"), "{label}");
            let split = format!("{front}{COMMENT}\n{back}");
            assert_eq!(document.replace_story_overlap_text(story, &marked, &split), Ok(true), "{label}");
            assert_eq!(document.story_overlap_text(story).unwrap(), split, "{label}");
            assert_eq!(document.story_paragraph_text(line(1)), Ok(back), "{label}");
            assert!(document.story_overlap_text(line(1)).is_err(), "{label}: the second line holds no mark of its own");
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                assert_eq!(reopen(&document, format).story_overlap_text(story).unwrap(), split, "{label} {format:?}");
            }
            // Enter before the mark carries it into the new paragraph.
            let (head, rest) = front.split_at(front.chars().next().unwrap().len_utf8());
            let moved = format!("{head}\n{rest}{COMMENT}\n{back}");
            assert_eq!(document.replace_story_overlap_text(story, &split, &moved), Ok(true), "{label}");
            assert_eq!(document.story_overlap_text(story).unwrap(), moved, "{label}");
            let [(at, control)] = document.hidden_comments_in(&CommentParagraph::Story(line(1)))[..] else { panic!("{label}: the comment went down") };
            assert_eq!(at, rest.len(), "{label}");
            assert_eq!(comment_text(&document, &CommentParagraph::Story(line(1)), control), "설명", "{label}");
            // Joined back into one paragraph.
            assert_eq!(document.replace_story_overlap_text(story, &moved, &marked), Ok(true), "{label}");
            assert_eq!(document.story_overlap_text(story).unwrap(), marked, "{label}");
            assert!(document.story_paragraph_text(line(1)).is_err(), "{label}: one paragraph again");
            let [(at, _)] = document.hidden_comments_in(&CommentParagraph::Story(story))[..] else { panic!("{label}") };
            assert_eq!(at, front.len(), "{label}");
        }
    }

    /// Hangul 2024 saved these (12-19, a private COM instance): a 머리말 `첫` / 제목 차례 표시 + `둘`
    /// (`MarkTitle`), and the same after Delete at the end of `첫` and `X` typed there: the joined
    /// paragraph keeps the mark at the joined place and `X` goes in front of it (`첫X` + mark +
    /// `둘`). The box joins such lines the same way (the core's old join did; the box's join refused
    /// them), typing there goes in front of the mark, and Enter there carries the mark down.
    #[test]
    fn joining_box_lines_keeps_a_title_mark_where_hangul_does() {
        use crate::HIDDEN_COMMENT_MARK as COMMENT;
        let marks = |paragraph: &::rhwp::model::paragraph::Paragraph| paragraph.title_marks.iter().map(|mark| mark.char_idx).collect::<Vec<_>>();
        let cases = [
            (include_bytes!("../../tests/fixtures/hangul-header-title-mark-2.hwp").as_slice(), include_bytes!("../../tests/fixtures/hangul-header-title-mark-joined.hwp").as_slice()),
            (include_bytes!("../../tests/fixtures/hangul-header-title-mark-2.hwpx").as_slice(), include_bytes!("../../tests/fixtures/hangul-header-title-mark-joined.hwpx").as_slice()),
        ];
        for (two, joined_by_hangul) in cases {
            let hangul = open_document(joined_by_hangul).unwrap();
            let CommentParagraph::Story(hangul_story) = header(&hangul) else { unreachable!() };
            let hangul_joined = story_paragraph(&hangul, hangul_story);
            assert_eq!((hangul_joined.text.as_str(), marks(&hangul_joined)), ("첫X둘", vec![2]));
            let mut document = open_document(two).unwrap();
            let CommentParagraph::Story(story) = header(&document) else { unreachable!() };
            let StoryParagraph::HeaderFooter { owner, .. } = story else { unreachable!() };
            let second = StoryParagraph::HeaderFooter { owner, paragraph: 1 };
            assert_eq!(marks(&story_paragraph(&document, second)), [0]);
            document.insert_hidden_comment_in(&CommentParagraph::Story(second), "둘".len()).unwrap();
            let marked = document.story_overlap_text(story).unwrap();
            assert_eq!(marked, format!("첫\n둘{COMMENT}"));
            let joined = format!("첫둘{COMMENT}");
            assert_eq!(document.replace_story_overlap_text(story, &marked, &joined), Ok(true));
            assert_eq!(marks(&story_paragraph(&document, story)), [1]);
            let typed = format!("첫X둘{COMMENT}");
            assert_eq!(document.replace_story_overlap_text(story, &joined, &typed), Ok(true));
            let one = story_paragraph(&document, story);
            assert_eq!((one.text.as_str(), marks(&one)), ("첫X둘", vec![2]), "as Hangul joined and typed");
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = reopen(&document, format);
                assert_eq!(reopened.story_overlap_text(story).unwrap(), typed, "{format:?}");
                assert_eq!(marks(&story_paragraph(&reopened, story)), [2], "{format:?}");
            }
            // Enter at the mark carries it down with the text after it.
            let split = format!("첫X\n둘{COMMENT}");
            assert_eq!(document.replace_story_overlap_text(story, &typed, &split), Ok(true));
            assert!(marks(&story_paragraph(&document, story)).is_empty());
            assert_eq!(marks(&story_paragraph(&document, second)), [0]);
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = reopen(&document, format);
                assert_eq!(reopened.story_overlap_text(story).unwrap(), split, "{format:?}");
                assert_eq!(marks(&story_paragraph(&reopened, second)), [0], "{format:?}");
            }
        }
    }

    /// A 새 번호 ending a story paragraph after a blank. Hangul 2024 puts a 새 번호 typed in a 머리말
    /// into the body paragraph (12-19, `NewNumber` there saves `hp:newNum` in the body), and after
    /// `앞 ` in the body it saves no place-holding blank in HWP or HWPX: the blank is a typed one and
    /// the number has its own slot after it. A stream that gives the blank the number's eight units
    /// (as the HWP reader does for a 0x12 number) is told apart by the paragraph's stream length; the
    /// box opens either: the typed blank shows as a letter, the number's own blank does not.
    #[test]
    fn a_new_number_ending_a_story_paragraph_after_a_blank_opens_in_its_box() {
        use crate::{CONTROL_MARK as FIXED, HIDDEN_COMMENT_MARK as COMMENT};
        use super::super::char_overlap_story::trailing_new_number_owns_blank as owns_blank;
        for bytes in [include_bytes!("../../tests/fixtures/hangul-new-number-blank.hwp").as_slice(),
            include_bytes!("../../tests/fixtures/hangul-new-number-blank.hwpx").as_slice()]
        {
            let document = open_document(bytes).unwrap();
            let body = &document.inner.core.document().sections[0].paragraphs[0];
            assert_eq!(body.text, "앞 ", "{:?} {} {:?}", body.char_offsets, body.char_count, body.control_text_positions());
            assert!(matches!(body.controls.last(), Some(Control::NewNumber(_))));
            assert_eq!(owns_blank(body), Some(false), "{:?} {}", body.char_offsets, body.char_count);
        }
        for owned in [false, true] {
            let mut document = open_document(HEADER_HWPX).unwrap();
            let CommentParagraph::Story(story) = header(&document) else { unreachable!() };
            let marked = document.story_overlap_text(story).unwrap();
            assert_eq!(marked, format!("머리{COMMENT}"));
            let blank = format!("머리{COMMENT} ");
            assert_eq!(document.replace_story_overlap_text(story, &marked, &blank), Ok(true));
            {
                let paragraph = header_paragraph_mut(&mut document, story);
                if paragraph.ctrl_data_records.len() == paragraph.controls.len() {
                    paragraph.ctrl_data_records.push(None);
                }
                paragraph.controls.push(Control::NewNumber(Default::default()));
                paragraph.char_count += if owned { 7 } else { 8 };
            }
            assert_eq!(owns_blank(&story_paragraph(&document, story)), Some(owned));
            let shown = if owned { format!("머리{COMMENT}{FIXED}") } else { format!("머리{COMMENT} {FIXED}") };
            assert_eq!(document.story_overlap_text(story).unwrap(), shown, "{owned}");
            let edited = format!("{shown}끝").replacen(FIXED, &format!("가{FIXED}"), 1);
            assert_eq!(document.replace_story_overlap_text(story, &shown, &edited), Ok(true), "{owned}");
            assert_eq!(document.story_overlap_text(story).unwrap(), edited, "{owned}");
            if !owned {
                for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                    assert_eq!(reopen(&document, format).story_overlap_text(story).unwrap(), edited, "{format:?}");
                }
            }
        }
    }
}
