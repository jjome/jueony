//! 숨은 설명 고치기: the comment's own paragraphs, edited as lines of text.
//!
//! Hangul 2024 opens the comment's editing screen with the caret before its first letter and
//! every keystroke there changes the comment's own paragraphs. Jueony has no such screen: its
//! text window shows a line for each paragraph, and what comes back is written into the same
//! paragraphs as the keystrokes would have been. A line that did not change keeps its paragraph
//! untouched; a changed line keeps its 문단 모양 and loses only the letters that differ, so the
//! 글자 모양 of the rest stays; a line break typed inside a paragraph divides it and one taken
//! away joins two, as Enter and Backspace do. Tables and other objects in the comment are not
//! shown, and no change of the text takes them away: when their paragraph's line goes they move
//! to the paragraph before it.
//!
//! Jueony's editing screen (12-17): the comment's paragraphs open as a document of their own,
//! where they are edited as the body is (글자·문단 모양, tables, pictures); closing it puts what
//! is there back into the comment as one edit (`set_hidden_comment_story`).

use ::rhwp::model::control::{Control, HiddenComment};
use ::rhwp::model::document::{DocInfo, Document as Model, Section};
use ::rhwp::model::paragraph::{CharShapeRef, LineSeg, Paragraph};
use ::rhwp::DocumentCore;

use super::{body_paragraph, typable_paragraph, EngineDocument};
use crate::{AppliedEdit, BodyParagraph, DocumentFormat, EditDocumentError, NewDocument, TextPosition, TextRange};

/// A 강제 줄 나눔 inside a paragraph as the text window shows it (a line there is a paragraph).
const LINE_BREAK: char = '↵';
/// Pairs of lines or letters the alignment may weigh; longer ones are compared from their two
/// ends only.
const MAX_ALIGNED: usize = 1_000_000;

fn shown(paragraph: &Paragraph) -> Vec<char> {
    paragraph.text.chars().map(|ch| if ch == '\n' { LINE_BREAK } else { ch }).collect()
}

/// What the text window shows: a line for each paragraph.
pub(super) fn comment_text(paragraphs: &[Paragraph]) -> String {
    paragraphs.iter().map(|paragraph| shown(paragraph).into_iter().collect::<String>()).collect::<Vec<_>>().join("\n")
}

/// The tables, objects and other controls the comment's paragraphs hold; the text window does
/// not show them.
pub(super) fn comment_objects(paragraphs: &[Paragraph]) -> usize {
    paragraphs.iter().map(|paragraph| paragraph.controls.len()).sum()
}

/// Letters the window may put in: no control code but a tab. Its ↵ is a 강제 줄 나눔, as it
/// shows one.
fn typed(text: &[char]) -> Result<String, EditDocumentError> {
    if text.iter().any(|ch| ch.is_control() && *ch != '\t') {
        return Err(EditDocumentError::InvalidRange);
    }
    Ok(text.iter().map(|ch| if *ch == LINE_BREAK { '\n' } else { *ch }).collect())
}

/// `other` joined to the end of `paragraph`, with the objects it holds. Where the two meet the
/// 글자 모양 is the joined text's own.
fn join(paragraph: &mut Paragraph, other: &Paragraph) {
    paragraph.merge_from(other);
    let mut shapes: Vec<CharShapeRef> = Vec::with_capacity(paragraph.char_shapes.len());
    for shape in paragraph.char_shapes.drain(..) {
        if shapes.last().is_some_and(|last| last.start_pos == shape.start_pos) {
            shapes.pop();
        }
        shapes.push(shape);
    }
    paragraph.char_shapes = shapes;
    paragraph.invalidate_layout_inputs();
}

fn remove_letters(paragraph: &mut Paragraph, at: usize, count: usize) -> Result<(), EditDocumentError> {
    if paragraph.delete_text_at(at, count) != count {
        return Err(EditDocumentError::UnsupportedContent);
    }
    paragraph.invalidate_layout_inputs();
    Ok(())
}

fn put_letters(paragraph: &mut Paragraph, at: usize, text: &str) {
    if !text.is_empty() {
        paragraph.insert_text_at(at, text);
        paragraph.invalidate_layout_inputs();
    }
}

/// The items of `old` and `new` that stay as they are, as (old, new) pairs in order: the longest
/// such run of pairs, so that what is added or removed moves nothing else. Two that are too long
/// to weigh keep only what they share at their ends.
fn kept<T: PartialEq>(old: &[T], new: &[T]) -> Vec<(usize, usize)> {
    let head = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let tail = old[head..].iter().rev().zip(new[head..].iter().rev()).take_while(|(a, b)| a == b).count();
    let mut kept: Vec<(usize, usize)> = (0..head).map(|index| (index, index)).collect();
    let (a, b) = (&old[head..old.len() - tail], &new[head..new.len() - tail]);
    if !a.is_empty() && !b.is_empty() && a.len() * b.len() <= MAX_ALIGNED {
        // lengths[i][j]: the most pairs a[i..] and b[j..] can keep.
        let mut lengths = vec![vec![0u32; b.len() + 1]; a.len() + 1];
        for i in (0..a.len()).rev() {
            for j in (0..b.len()).rev() {
                lengths[i][j] = if a[i] == b[j] { lengths[i + 1][j + 1] + 1 } else { lengths[i + 1][j].max(lengths[i][j + 1]) };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < a.len() && j < b.len() {
            if a[i] == b[j] {
                kept.push((head + i, head + j));
                i += 1;
                j += 1;
            } else if lengths[i + 1][j] >= lengths[i][j + 1] {
                i += 1;
            } else {
                j += 1;
            }
        }
    }
    kept.extend((0..tail).map(|index| (old.len() - tail + index, new.len() - tail + index)));
    kept
}

/// What lies between the kept items, as (first old, old count, first new, new count), from the
/// last change to the first so that applying one moves nothing a later one names.
fn changes<T: PartialEq>(old: &[T], new: &[T]) -> Vec<(usize, usize, usize, usize)> {
    let mut changes = Vec::new();
    let (mut next_old, mut next_new) = (0, 0);
    for (kept_old, kept_new) in kept(old, new).into_iter().chain([(old.len(), new.len())]) {
        if kept_old > next_old || kept_new > next_new {
            changes.push((next_old, kept_old - next_old, next_new, kept_new - next_new));
        }
        next_old = kept_old + 1;
        next_new = kept_new + 1;
    }
    changes.reverse();
    changes
}

/// One paragraph's text becomes `line`; only the letters that differ are typed again.
fn retype(paragraph: &mut Paragraph, line: &[char]) -> Result<(), EditDocumentError> {
    let old = shown(paragraph);
    for (at, removed, first, added) in changes(&old, line) {
        let added = typed(&line[first..first + added])?;
        if removed > 0 {
            remove_letters(paragraph, at, removed)?;
        }
        put_letters(paragraph, at, &added);
    }
    Ok(())
}

/// A new paragraph for `line`: in the look of the paragraph `above` it, as Enter at that one's
/// end would start it, or, at the very top, in the look `below` begins with.
fn new_paragraph(above: Option<&Paragraph>, below: Option<&Paragraph>, line: &[char]) -> Result<Paragraph, EditDocumentError> {
    let like = above.or(below);
    let mut paragraph = like.map_or_else(Paragraph::new_empty, Paragraph::new_empty_like);
    if let (None, Some(first)) = (above, below.and_then(|below| below.char_shapes.first())) {
        paragraph.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: first.char_shape_id }];
    }
    if let Some(line_seg) = like.and_then(|like| like.line_segs.first()) {
        paragraph.line_segs = vec![LineSeg { text_start: 0, ..line_seg.clone() }];
    }
    put_letters(&mut paragraph, 0, &typed(line)?);
    Ok(paragraph)
}

/// The paragraph and the letter in it at `offset` of the paragraphs' texts joined by a break.
fn place(lengths: &[usize], mut offset: usize) -> (usize, usize) {
    for (index, length) in lengths.iter().enumerate() {
        if offset <= *length {
            return (index, offset);
        }
        offset -= length + 1;
    }
    (lengths.len().saturating_sub(1), lengths.last().copied().unwrap_or(0))
}

/// Paragraphs `first..first + count`, none holding an object, become `lines` when the two differ
/// in number: the letters and breaks that differ are taken out and typed again, so a break typed
/// inside a paragraph divides it with its 글자 모양 and one taken away joins two.
fn retype_joined(paragraphs: &mut Vec<Paragraph>, first: usize, count: usize, lines: &[Vec<char>]) -> Result<(), EditDocumentError> {
    let texts: Vec<Vec<char>> = paragraphs[first..first + count].iter().map(shown).collect();
    let lengths: Vec<usize> = texts.iter().map(Vec::len).collect();
    let old = texts.join(&'\n');
    let new = lines.join(&'\n');
    for (start, removed, first_added, added) in changes(&old, &new) {
        let (from, from_at) = place(&lengths, start);
        let (to, to_at) = place(&lengths, start + removed);
        let (from, to) = (first + from, first + to);
        if from != to {
            let rest = lengths[from - first] - from_at;
            remove_letters(&mut paragraphs[from], from_at, rest)?;
            remove_letters(&mut paragraphs[to], 0, to_at)?;
            let last = paragraphs.remove(to);
            paragraphs.drain(from + 1..to);
            join(&mut paragraphs[from], &last);
        } else if removed > 0 {
            remove_letters(&mut paragraphs[from], from_at, removed)?;
        }
        let (mut index, mut at) = (from, from_at);
        for (piece, text) in new[first_added..first_added + added].split(|ch| *ch == '\n').enumerate() {
            if piece > 0 {
                let rest = paragraphs[index].split_at(at);
                paragraphs[index].invalidate_layout_inputs();
                index += 1;
                paragraphs.insert(index, rest);
                paragraphs[index].invalidate_layout_inputs();
                at = 0;
            }
            put_letters(&mut paragraphs[index], at, &typed(text)?);
            at += text.len();
        }
    }
    Ok(())
}

/// Paragraphs `first..first + count` become `lines`.
fn rewrite(paragraphs: &mut Vec<Paragraph>, first: usize, count: usize, lines: &[Vec<char>]) -> Result<(), EditDocumentError> {
    let plain = paragraphs[first..first + count].iter().all(|paragraph| paragraph.controls.is_empty() && paragraph.field_ranges.is_empty());
    if count != lines.len() && count > 0 && !lines.is_empty() && plain {
        return retype_joined(paragraphs, first, count, lines);
    }
    let paired = count.min(lines.len());
    for (offset, line) in lines[..paired].iter().enumerate() {
        retype(&mut paragraphs[first + offset], line)?;
    }
    // More lines than before: each starts a paragraph after the one above it.
    for (offset, line) in lines.iter().enumerate().skip(paired) {
        let index = first + offset;
        let above = index.checked_sub(1).and_then(|above| paragraphs.get(above));
        let paragraph = new_paragraph(above, paragraphs.get(index), line)?;
        paragraphs.insert(index, paragraph);
    }
    // Fewer lines: the paragraphs left over go. One that holds objects hands them to the
    // paragraph before it (the one after it when it is the first), as joining the two would.
    for index in (first + paired..first + count).rev() {
        let mut gone = paragraphs.remove(index);
        if gone.controls.is_empty() {
            continue;
        }
        let letters = gone.text.chars().count();
        if letters > 0 {
            remove_letters(&mut gone, 0, letters)?;
        }
        if index > 0 {
            join(&mut paragraphs[index - 1], &gone);
        } else if let Some(next) = paragraphs.first_mut() {
            let (shape, style) = (next.para_shape_id, next.style_id);
            join(&mut gone, next);
            gone.para_shape_id = shape;
            gone.style_id = style;
            *next = gone;
        } else {
            paragraphs.push(gone);
        }
    }
    Ok(())
}

/// The comment's paragraphs changed to read `text` (a line for each paragraph).
pub(super) fn set_comment_text(paragraphs: &mut Vec<Paragraph>, text: &str) -> Result<(), EditDocumentError> {
    let old: Vec<Vec<char>> = paragraphs.iter().map(shown).collect();
    let new: Vec<Vec<char>> = text.split('\n').map(|line| line.chars().collect()).collect();
    // The lines that stay keep their paragraphs; the runs of lines between them are rewritten.
    for (first, count, first_line, lines) in changes(&old, &new) {
        rewrite(paragraphs, first, count, &new[first_line..first_line + lines])?;
    }
    (comment_text(paragraphs) == text).then_some(()).ok_or(EditDocumentError::EditFailed)
}

/// The paragraphs of the 숨은 설명 that is control `control` of body paragraph `target`.
pub(super) fn comment_paragraphs(core: &DocumentCore, target: BodyParagraph, control: usize) -> Result<&[Paragraph], EditDocumentError> {
    match body_paragraph(core, target).and_then(|paragraph| paragraph.controls.get(control)) {
        Some(Control::HiddenComment(comment)) => Ok(&comment.paragraphs),
        _ => Err(EditDocumentError::InvalidRange),
    }
}

/// `document` without its sections: its 글자·문단 모양, styles, pictures and the rest.
fn without_sections(document: &Model) -> Model {
    Model {
        header: document.header.clone(),
        doc_properties: document.doc_properties.clone(),
        doc_info: document.doc_info.clone(),
        sections: Vec::new(),
        preview: None,
        bin_data_content: document.bin_data_content.clone(),
        extra_streams: document.extra_streams.clone(),
        hwpx_aux_entries: document.hwpx_aux_entries.clone(),
        is_hwp3_variant: document.is_hwp3_variant,
        is_hwpx_variant: document.is_hwpx_variant,
        provenance: document.provenance.clone(),
    }
}

/// The section of the comment's editing screen: the paper and margins of `around`, the section
/// the comment is in, in one column, without its 바탕쪽 or line numbers; its first paragraph
/// holds the 구역·단 정의 alone, as a blank document's does, and `more` follow it.
fn screen_section(around: &Section, more: Vec<Paragraph>) -> Result<Section, EditDocumentError> {
    let blank = EngineDocument::create(NewDocument::A4Portrait).map_err(|_| EditDocumentError::EditFailed)?;
    let mut first = blank.core.document().sections.first().and_then(|section| section.paragraphs.first()).cloned()
        .ok_or(EditDocumentError::EditFailed)?;
    let mut section_def = around.section_def.clone();
    section_def.master_pages.clear();
    section_def.line_numbers = Default::default();
    for control in &mut first.controls {
        if let Control::SectionDef(definition) = control {
            **definition = section_def.clone();
        }
    }
    Ok(Section {
        section_def,
        paragraphs: std::iter::once(first).chain(more).collect(),
        raw_stream: None,
        raw_provenance: None,
    })
}

/// `foreign`'s paragraphs put in at the start of paragraph `paragraph` (an empty one) of section
/// `section`, with the 글자·문단 모양, styles and pictures they use found in or added to `core`'s
/// document; the empty paragraph takes the first one's look.
fn put_in(core: &mut DocumentCore, section: usize, paragraph: usize, foreign: Model) -> Result<(), EditDocumentError> {
    let reply = core.paste_foreign_document_content_native(section, paragraph, 0, foreign, false)
        .map_err(|_| EditDocumentError::UnsupportedContent)?;
    if reply.contains("\"ok\":false") {
        return Err(EditDocumentError::UnsupportedContent);
    }
    Ok(())
}

/// The editing screen began with the document's own lists of looks, in their order, and only
/// adds to their ends; saving and reading it again may change how an entry compares. Its first
/// entries become the document's own again, so that what the screen did not add is found in the
/// document as it is and only what it added is new.
fn align_info(screen: &mut DocInfo, document: &DocInfo) {
    fn align<T: Clone>(screen: &mut [T], document: &[T]) {
        for (own, kept) in screen.iter_mut().zip(document) {
            *own = kept.clone();
        }
    }
    align(&mut screen.char_shapes, &document.char_shapes);
    align(&mut screen.para_shapes, &document.para_shapes);
    align(&mut screen.styles, &document.styles);
    align(&mut screen.border_fills, &document.border_fills);
    align(&mut screen.tab_defs, &document.tab_defs);
    align(&mut screen.numberings, &document.numberings);
    align(&mut screen.bullets, &document.bullets);
    for (fonts, kept) in screen.font_faces.iter_mut().zip(&document.font_faces) {
        align(fonts, kept);
    }
}

/// Whether `after` holds 글자·문단 모양, styles, fonts, borders, numbering or pictures `before`
/// does not.
pub(super) fn info_grew(before: &DocInfo, after: &DocInfo) -> bool {
    before.char_shapes.len() != after.char_shapes.len()
        || before.para_shapes.len() != after.para_shapes.len()
        || before.styles.len() != after.styles.len()
        || before.border_fills.len() != after.border_fills.len()
        || before.tab_defs.len() != after.tab_defs.len()
        || before.numberings.len() != after.numberings.len()
        || before.bullets.len() != after.bullets.len()
        || before.bin_data_list.len() != after.bin_data_list.len()
        || before.font_faces.len() != after.font_faces.len()
        || before.font_faces.iter().zip(&after.font_faces).any(|(a, b)| a.len() != b.len())
}

/// The LIST_HEADER Hangul 2024 writes in HWP for a 숨은 설명 it made (12-16, fixture
/// `hangul-comment-index.hwp`): 16 bytes, the paragraph count first (written anew on saving).
const HANGUL_LIST_HEADER: [u8; 16] = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

/// Each 숨은 설명 of a paragraph: its control index and text scalar.
pub(super) fn comment_scalars(paragraph: &Paragraph) -> Vec<(usize, usize)> {
    paragraph.controls.iter().zip(paragraph.control_text_positions()).enumerate()
        .filter(|(_, (control, _))| matches!(control, Control::HiddenComment(_)))
        .map(|(index, (_, position))| (index, position))
        .collect()
}

/// A new 숨은 설명 as Hangul 2024 makes it (입력 > 주석 > 숨은 설명, 12-17): one empty paragraph
/// in the 글자·문단 모양 of style 0 (바탕글), whatever the caret's look is, and in HWP the list
/// header and paragraph records Hangul writes.
pub(super) fn new_comment(document: &Model) -> HiddenComment {
    let style = document.doc_info.styles.first();
    let mut paragraph = Paragraph::new_empty();
    paragraph.style_id = 0;
    paragraph.para_shape_id = style.map_or(0, |style| style.para_shape_id);
    paragraph.char_shapes = vec![CharShapeRef { start_pos: 0, char_shape_id: style.map_or(0, |style| u32::from(style.char_shape_id)) }];
    HiddenComment { paragraphs: vec![paragraph], paragraphs_beside_header: true, list_header: Some(HANGUL_LIST_HEADER.to_vec()) }
}

impl EngineDocument {
    /// 입력 > 주석 > 숨은 설명: a new, empty 숨은 설명 at the body caret `at`, as one edit. Gives
    /// its control index in the caret's paragraph. In Hangul's own HWP only the records of that
    /// paragraph change.
    pub(crate) fn insert_hidden_comment(&mut self, at: TextPosition) -> Result<usize, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let target = at.paragraph;
        let paragraph = typable_paragraph(&self.core, target, &(at.byte..at.byte))?;
        let offset = paragraph.text.get(..at.byte).ok_or(InvalidRange)?.chars().count();
        let (text, count) = (paragraph.text.clone(), paragraph.controls.len());
        let comment = new_comment(self.core.document());
        let kept = super::modify_data::stored_before(&self.core, target.section)?;
        let links = super::control_codes::field_ids(&self.core, target);
        self.atomic_edit(|core| {
            let control = core.insert_hidden_comment_native(target.section, target.paragraph, offset, comment).map_err(|_| EditFailed)?;
            super::control_codes::repoint_field_ranges(core, target, &links)?;
            if let Some(before) = &kept {
                if !super::modify_data::keep_stored_added(core, target.section, before, (target.paragraph, control)) {
                    return Err(UnsupportedContent);
                }
            }
            let paragraph = body_paragraph(core, target).ok_or(EditFailed)?;
            let placed = paragraph.text == text && paragraph.controls.len() == count + 1
                && matches!(paragraph.controls.get(control), Some(Control::HiddenComment(_)));
            placed.then_some(control).ok_or(EditFailed)
        })
    }

    /// How many 숨은 설명 sit right at the start of `range`.
    pub(super) fn hidden_comments_at(&self, range: &TextRange) -> usize {
        let Some(paragraph) = body_paragraph(&self.core, range.paragraph) else { return 0 };
        let Some(start) = paragraph.text.get(..range.bytes.start).map(|prefix| prefix.chars().count()) else { return 0 };
        comment_scalars(paragraph).into_iter().filter(|&(_, position)| position == start).count()
    }

    /// Text typed where a 숨은 설명 sits goes after it, as in Hangul 2024, whose caret after
    /// 닫기 stands right after the comment (at a paragraph's end the core would leave the comment
    /// behind the text). One edit.
    pub(super) fn replace_text_after_hidden_comments(&mut self, range: TextRange, replacement: &str, given: Option<u32>) -> Result<AppliedEdit, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange};
        let target = range.paragraph;
        let held = self.hidden_comments_at(&range);
        let start = body_paragraph(&self.core, target).and_then(|paragraph| paragraph.text.get(..range.bytes.start))
            .map(|prefix| prefix.chars().count()).ok_or(InvalidRange)?;
        let links = super::control_codes::field_ids(&self.core, target);
        let snapshot = given.unwrap_or_else(|| {
            self.prune_checkpoints();
            self.core.save_snapshot_native()
        });
        let result = self.replace_plain_text_with_rollback(range, replacement, Some(snapshot)).and_then(|edit| {
            Self::apply_with_rollback(&mut self.core, snapshot, |core| {
                for _ in 0..held {
                    let paragraph = body_paragraph(core, target).ok_or(EditFailed)?;
                    let placed = comment_scalars(paragraph);
                    if placed.iter().filter(|&&(_, position)| position == start).count() >= held {
                        break;
                    }
                    // The first one carried behind the new text goes back in front of it.
                    let &(index, _) = placed.iter().find(|&&(_, position)| position > start).ok_or(EditFailed)?;
                    let Some(Control::HiddenComment(comment)) = paragraph.controls.get(index).cloned() else { return Err(EditFailed) };
                    core.delete_control_native(target.section, target.paragraph, index).map_err(|_| EditFailed)?;
                    core.insert_hidden_comment_native(target.section, target.paragraph, start, *comment).map_err(|_| EditFailed)?;
                }
                super::control_codes::repoint_field_ranges(core, target, &links)?;
                let kept = body_paragraph(core, target).map(comment_scalars).unwrap_or_default();
                (kept.iter().filter(|&&(_, position)| position == start).count() >= held).then_some(edit).ok_or(EditFailed)
            })
        });
        if given.is_none() {
            self.core.discard_snapshot_native(snapshot);
        }
        result
    }

    /// 숨은 설명's editing screen (Hangul 2024 opens one with a 숨은 설명 tab): the comment's
    /// paragraphs as a document of their own, with this document's 글자·문단 모양, styles and
    /// pictures and the paper of the section the comment is in, saved in the format this
    /// document was opened from. What is edited there comes back with
    /// [`Self::set_hidden_comment_story`].
    pub(crate) fn hidden_comment_story(&self, target: BodyParagraph, control: usize) -> Result<Vec<u8>, EditDocumentError> {
        let paragraphs = comment_paragraphs(&self.core, target, control)?.to_vec();
        self.comment_screen(paragraphs, target.section)
    }

    /// The editing screen of a 숨은 설명 holding `paragraphs` in section `section` (in the body or
    /// in a cell, text box, 머리말/꼬리말 or note of that section).
    pub(super) fn comment_screen(&self, paragraphs: Vec<Paragraph>, section: usize) -> Result<Vec<u8>, EditDocumentError> {
        let around = self.core.document().sections.get(section).ok_or(EditDocumentError::InvalidRange)?;
        self.comment_screen_in(paragraphs, around)
    }

    /// [`Self::comment_screen`] on the paper of `around`, which need not be a section of this
    /// document.
    pub(super) fn comment_screen_in(&self, paragraphs: Vec<Paragraph>, around: &Section) -> Result<Vec<u8>, EditDocumentError> {
        self.comment_screen_numbered(paragraphs, around, None)
    }

    /// [`Self::comment_screen_in`] where the first 각주 number (미주 with `true`) is the one given.
    pub(super) fn comment_screen_numbered(
        &self, paragraphs: Vec<Paragraph>, around: &Section, number: Option<(bool, u16)>,
    ) -> Result<Vec<u8>, EditDocumentError> {
        let document = self.core.document();
        let mut screen = without_sections(document);
        if let Some((endnote, number)) = number {
            let start = if endnote { &mut screen.doc_properties.endnote_start_num } else { &mut screen.doc_properties.footnote_start_num };
            *start = number.max(1);
            screen.doc_properties.raw_data = None;
            screen.doc_info.raw_stream = None;
        }
        screen.sections.push(screen_section(around, Vec::new())?);
        let mut story = EngineDocument::create(NewDocument::A4Portrait).map_err(|_| EditDocumentError::EditFailed)?;
        story.core.set_document(screen);
        story.opened_format = self.opened_format;
        if !paragraphs.is_empty() {
            let mut foreign = without_sections(document);
            foreign.sections.push(Section { paragraphs, raw_stream: None, raw_provenance: None, section_def: around.section_def.clone() });
            put_in(&mut story.core, 0, 0, foreign)?;
        }
        story.encode(self.opened_format.unwrap_or(DocumentFormat::Hwpx)).map_err(|_| EditDocumentError::UnsupportedContent)
    }

    /// The paragraphs of the editing screen `story` (from [`Self::hidden_comment_story`], edited)
    /// made this document's, for a comment in section `section`: what they use is found in this
    /// document's 글자·문단 모양, styles and pictures or added to them. Also the document info
    /// and pictures with what was added.
    pub(super) fn story_paragraphs(&self, section: usize, story: &[u8]) -> Result<(Vec<Paragraph>, Model), EditDocumentError> {
        let around = self.core.document().sections.get(section).ok_or(EditDocumentError::InvalidRange)?;
        self.story_paragraphs_in(around, story)
    }

    /// [`Self::story_paragraphs`] for a story on the paper of `around`.
    pub(super) fn story_paragraphs_in(&self, around: &Section, story: &[u8]) -> Result<(Vec<Paragraph>, Model), EditDocumentError> {
        let foreign = DocumentCore::from_bytes(story).map_err(|_| EditDocumentError::InvalidRange)?;
        if foreign.document().sections.len() != 1 {
            return Err(EditDocumentError::InvalidRange);
        }
        let document = self.core.document();
        // The whole document goes with it, so that a field the comment holds gets an ID no other
        // field has.
        let mut scratch = document.clone();
        scratch.sections.push(screen_section(around, vec![Paragraph::new_empty()])?);
        let last = scratch.sections.len() - 1;
        let mut core = EngineDocument::create(NewDocument::A4Portrait).map_err(|_| EditDocumentError::EditFailed)?.core;
        core.set_document(scratch);
        let mut foreign = foreign.document().clone();
        align_info(&mut foreign.doc_info, &core.document().doc_info);
        put_in(&mut core, last, 1, foreign)?;
        let mut merged = std::mem::take(core.document_mut());
        let mut section = merged.sections.pop().ok_or(EditDocumentError::EditFailed)?;
        if section.paragraphs.len() < 2 {
            return Err(EditDocumentError::EditFailed);
        }
        let paragraphs = section.paragraphs.split_off(1);
        Ok((paragraphs, merged))
    }
}

#[cfg(test)]
mod tests {
    use ::rhwp::model::control::Control;
    use ::rhwp::model::paragraph::Paragraph;

    use super::{comment_text, set_comment_text};
    use crate::{open_document, BodyParagraph, Document, DocumentFormat, ModifyData, ModifyKind, TextPosition};

    /// What Hangul 2024 saved (12-15, a private COM instance): `설명 [숨은 설명] 뒤끝`, whose
    /// comment is `더첫줄` plain and `굵게` bold, then `둘째줄` bold and centred; `셋째`; and
    /// `표설명 [숨은 설명]`, whose comment is `표 앞글` and a paragraph holding a 1×2 table (`칸글`).
    const HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-hidden-comment.hwp");
    const HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-hidden-comment.hwpx");

    fn body(paragraph: usize) -> BodyParagraph {
        BodyParagraph { section: 0, paragraph }
    }

    /// The documents the changes are tried on: Hangul's HWPX and HWP, and the HWPX saved by
    /// Jueony as HWP. In Hangul's HWP the comment's records are written as stored (12-16).
    fn sources() -> Vec<(&'static str, Vec<u8>)> {
        let saved = open_document(HWPX).unwrap().encode(DocumentFormat::Hwp).expect("Hangul's HWPX saved as HWP");
        vec![("hwpx", HWPX.to_vec()), ("hangul hwp", HWP.to_vec()), ("hwp", saved)]
    }

    /// The control index of the comment in body paragraph `paragraph`, found as 고치기 finds it.
    fn found(document: &Document, paragraph: usize, lead: &str) -> usize {
        let target = document.modify_target(TextPosition { paragraph: body(paragraph), byte: lead.len() }).expect("a 숨은 설명");
        assert_eq!(target.kind, ModifyKind::HiddenComment);
        target.control
    }

    fn paragraphs(document: &Document, paragraph: usize, control: usize) -> &[Paragraph] {
        let Control::HiddenComment(comment) = &document.inner.core.document().sections[0].paragraphs[paragraph].controls[control] else {
            panic!("not a 숨은 설명");
        };
        &comment.paragraphs
    }

    /// A paragraph's letters in runs of one 글자 모양, with whether the run is bold.
    fn runs(document: &Document, paragraph: &Paragraph) -> Vec<(String, bool)> {
        let shapes = &document.inner.core.document().doc_info.char_shapes;
        let mut runs: Vec<(String, u32)> = Vec::new();
        for (index, letter) in paragraph.text.chars().enumerate() {
            let shape = paragraph.char_shape_id_at(index).expect("a 글자 모양");
            if let Some((letters, _)) = runs.last_mut().filter(|(_, last)| *last == shape) {
                letters.push(letter);
            } else {
                runs.push((letter.to_string(), shape));
            }
        }
        runs.into_iter().map(|(letters, shape)| (letters, shapes[shape as usize].bold)).collect()
    }

    fn run(letters: &str, bold: bool) -> (String, bool) {
        (letters.to_owned(), bold)
    }

    fn text(lines: &str, objects: usize) -> ModifyData {
        ModifyData::HiddenComment { text: lines.into(), objects }
    }

    /// Every format the changed document is saved in and opened from again.
    fn reopened(document: &Document, label: &str) -> Vec<(String, Document)> {
        [DocumentFormat::Hwp, DocumentFormat::Hwpx].into_iter().map(|format| {
            let bytes = document.encode(format).unwrap_or_else(|error| panic!("{label} → {format:?}: {error:?}"));
            (format!("{label} → {format:?}"), open_document(&bytes).unwrap())
        }).collect()
    }

    #[test]
    fn a_comment_reads_as_lines_with_its_objects_counted() {
        for (label, bytes) in [("hwp", HWP.to_vec()), ("hwpx", HWPX.to_vec())] {
            let document = open_document(&bytes).unwrap();
            let first = found(&document, 0, "설명  뒤끝");
            assert_eq!(document.modify_data(body(0), first), Some(text("더첫줄굵게\n둘째줄", 0)), "{label}");
            let [one, two] = paragraphs(&document, 0, first) else { panic!("{label}") };
            assert_eq!(runs(&document, one), [run("더첫줄", false), run("굵게", true)], "{label}");
            assert_eq!(runs(&document, two), [run("둘째줄", true)], "{label}");
            assert_ne!(one.para_shape_id, two.para_shape_id, "{label}: the second paragraph is centred");
            // The comment that holds a table opens too: its text alone, the table counted.
            let second = found(&document, 2, "표설명 ");
            assert_eq!(document.modify_data(body(2), second), Some(text("표 앞글\n\n", 1)), "{label}");
        }
    }

    /// Letters typed into both lines: the letters that stay keep their 글자 모양, each line its
    /// 문단 모양, in the document and in both formats.
    #[test]
    fn changed_lines_keep_their_character_and_paragraph_shapes() {
        for (label, bytes) in sources() {
            let mut document = open_document(&bytes).unwrap();
            let comment = found(&document, 0, "설명  뒤끝");
            let shapes: Vec<u16> = paragraphs(&document, 0, comment).iter().map(|paragraph| paragraph.para_shape_id).collect();
            let changed = text("앞더첫 줄굵은게뒤\n둘째 줄!", 0);
            assert!(document.set_modify_data(body(0), comment, &changed).unwrap(), "{label}");
            assert!(!document.set_modify_data(body(0), comment, &changed).unwrap(), "{label}: the same text changes nothing");
            let check = |document: &Document, label: &str| {
                let comment = found(document, 0, "설명  뒤끝");
                assert_eq!(document.modify_data(body(0), comment), Some(changed.clone()), "{label}");
                let [one, two] = paragraphs(document, 0, comment) else { panic!("{label}") };
                assert_eq!(runs(document, one), [run("앞더첫 줄", false), run("굵은게뒤", true)], "{label}");
                assert_eq!(runs(document, two), [run("둘째 줄!", true)], "{label}");
                assert_ne!(one.para_shape_id, two.para_shape_id, "{label}");
                assert_eq!(document.paragraph_text(body(0)).unwrap(), "설명  뒤끝", "{label}");
            };
            check(&document, label);
            let now: Vec<u16> = paragraphs(&document, 0, comment).iter().map(|paragraph| paragraph.para_shape_id).collect();
            assert_eq!(now, shapes, "{label}");
            for (label, document) in reopened(&document, label) {
                check(&document, &label);
            }
        }
    }

    /// Enter inside a line divides its paragraph, each half keeping its 글자 모양; taking the
    /// break away joins them again; lines added and removed leave the other paragraphs alone.
    #[test]
    fn line_breaks_divide_and_join_paragraphs_like_enter_and_backspace() {
        for (label, bytes) in sources() {
            let mut document = open_document(&bytes).unwrap();
            let comment = found(&document, 0, "설명  뒤끝");
            let (left, centred) = {
                let [one, two] = paragraphs(&document, 0, comment) else { panic!("{label}") };
                (one.para_shape_id, two.para_shape_id)
            };
            assert!(document.set_modify_data(body(0), comment, &text("더첫줄\n굵게\n둘째줄", 0)).unwrap(), "{label}");
            {
                let [one, two, three] = paragraphs(&document, 0, comment) else { panic!("{label}") };
                assert_eq!(runs(&document, one), [run("더첫줄", false)], "{label}");
                assert_eq!(runs(&document, two), [run("굵게", true)], "{label}");
                assert_eq!(runs(&document, three), [run("둘째줄", true)], "{label}");
                assert_eq!([one.para_shape_id, two.para_shape_id, three.para_shape_id], [left, left, centred], "{label}");
            }
            for (label, document) in reopened(&document, label) {
                let comment = found(&document, 0, "설명  뒤끝");
                assert_eq!(document.modify_data(body(0), comment), Some(text("더첫줄\n굵게\n둘째줄", 0)), "{label}");
                let [_, two, three] = paragraphs(&document, 0, comment) else { panic!("{label}") };
                assert_eq!(runs(&document, two), [run("굵게", true)], "{label}");
                assert_ne!(two.para_shape_id, three.para_shape_id, "{label}");
            }
            // Joined again, the comment is as Hangul saved it.
            assert!(document.set_modify_data(body(0), comment, &text("더첫줄굵게\n둘째줄", 0)).unwrap(), "{label}");
            {
                let [one, two] = paragraphs(&document, 0, comment) else { panic!("{label}") };
                assert_eq!(runs(&document, one), [run("더첫줄", false), run("굵게", true)], "{label}");
                assert_eq!([one.para_shape_id, two.para_shape_id], [left, centred], "{label}");
            }
            // A line above, one between and one below: the two old paragraphs are not touched.
            assert!(document.set_modify_data(body(0), comment, &text("맨 위\n더첫줄굵게\n사이\n둘째줄\n맨 아래", 0)).unwrap(), "{label}");
            {
                let [top, one, between, two, bottom] = paragraphs(&document, 0, comment) else { panic!("{label}") };
                assert_eq!(runs(&document, top), [run("맨 위", false)], "{label}: the look the first paragraph begins with");
                assert_eq!(runs(&document, one), [run("더첫줄", false), run("굵게", true)], "{label}");
                assert_eq!(runs(&document, between), [run("사이", true)], "{label}: as Enter at the end of the line above");
                assert_eq!(runs(&document, two), [run("둘째줄", true)], "{label}");
                assert_eq!(runs(&document, bottom), [run("맨 아래", true)], "{label}");
                assert_eq!([top.para_shape_id, one.para_shape_id, between.para_shape_id, two.para_shape_id, bottom.para_shape_id],
                    [left, left, left, centred, centred], "{label}");
            }
            // All but the centred line taken away: its paragraph stays as it was.
            assert!(document.set_modify_data(body(0), comment, &text("둘째줄", 0)).unwrap(), "{label}");
            for (label, document) in reopened(&document, label) {
                let comment = found(&document, 0, "설명  뒤끝");
                let [only] = paragraphs(&document, 0, comment) else { panic!("{label}") };
                assert_eq!(runs(&document, only), [run("둘째줄", true)], "{label}");
            }
            assert_eq!(paragraphs(&document, 0, comment)[0].para_shape_id, centred, "{label}");
        }
    }

    fn table_cell_text(paragraphs: &[Paragraph]) -> Vec<String> {
        paragraphs.iter().flat_map(|paragraph| &paragraph.controls).filter_map(|control| match control {
            Control::Table(table) => Some(table.cells.iter().flat_map(|cell| &cell.paragraphs).map(|paragraph| paragraph.text.clone()).collect::<Vec<_>>().join("|")),
            _ => None,
        }).collect()
    }

    /// The comment that holds a table: its text changes, lines come and go, and the table stays
    /// with its own text, in the document and in both formats.
    #[test]
    fn a_comment_with_a_table_changes_its_text_and_keeps_the_table() {
        for (label, bytes) in sources() {
            for lines in ["표 앞 글!\n\n", "표 앞글\n\n뒤에 한 줄\n또 한 줄", "고친 글", "", "새 첫 줄\n표 앞글\n\n"] {
                let mut document = open_document(&bytes).unwrap();
                let comment = found(&document, 2, "표설명 ");
                assert_eq!(table_cell_text(paragraphs(&document, 2, comment)), ["칸글|"], "{label}");
                let changed = text(lines, 1);
                assert!(document.set_modify_data(body(2), comment, &changed).unwrap(), "{label} {lines:?}");
                assert_eq!(document.modify_data(body(2), comment), Some(changed.clone()), "{label} {lines:?}");
                assert_eq!(table_cell_text(paragraphs(&document, 2, comment)), ["칸글|"], "{label} {lines:?}");
                assert_eq!(document.paragraph_text(body(2)).unwrap(), "표설명 ", "{label} {lines:?}");
                for (label, document) in reopened(&document, label) {
                    let comment = found(&document, 2, "표설명 ");
                    assert_eq!(document.modify_data(body(2), comment), Some(changed.clone()), "{label} {lines:?}");
                    assert_eq!(table_cell_text(paragraphs(&document, 2, comment)), ["칸글|"], "{label} {lines:?}");
                    // The other comment is as it was.
                    let other = found(&document, 0, "설명  뒤끝");
                    assert_eq!(document.modify_data(body(0), other), Some(text("더첫줄굵게\n둘째줄", 0)), "{label} {lines:?}");
                }
            }
        }
    }

    #[test]
    fn a_comment_refuses_control_codes_and_stays_as_it_was() {
        let mut document = open_document(HWPX).unwrap();
        let comment = found(&document, 0, "설명  뒤끝");
        let before = document.encode(DocumentFormat::Hwpx).unwrap();
        assert!(document.set_modify_data(body(0), comment, &text("더첫줄\u{1}굵게\n둘째줄", 0)).is_err());
        assert!(document.set_modify_data(body(0), comment, &text(&"가".repeat(4097), 0)).is_err());
        assert_eq!(document.encode(DocumentFormat::Hwpx).unwrap(), before);
        // Hangul's own HWP refuses the same and its file stays byte for byte.
        let mut hangul = open_document(HWP).unwrap();
        let saved = hangul.encode(DocumentFormat::Hwp).unwrap();
        let comment = found(&hangul, 0, "설명  뒤끝");
        assert!(hangul.set_modify_data(body(0), comment, &text("더첫줄\u{1}굵게\n둘째줄", 0)).is_err());
        assert_eq!(hangul.modify_data(body(0), comment), Some(text("더첫줄굵게\n둘째줄", 0)));
        assert!(hangul.encode(DocumentFormat::Hwp).unwrap() == saved);
        let comment = found(&document, 0, "설명  뒤끝");
        // The count of objects is the document's own, whatever the caller held.
        assert!(!document.set_modify_data(body(0), comment, &text("더첫줄굵게\n둘째줄", 7)).unwrap());
    }

    /// A 강제 줄 나눔 inside a paragraph shows as ↵ and stays one; a ↵ typed is one too.
    #[test]
    fn a_forced_line_break_shows_as_a_mark_and_stays_inside_its_paragraph() {
        let mut first = Paragraph::new_empty();
        first.insert_text_at(0, "가\n나");
        let mut paragraphs = vec![first, Paragraph::new_empty()];
        assert_eq!(comment_text(&paragraphs), "가↵나\n");
        set_comment_text(&mut paragraphs, "가↵나다\n라↵마").unwrap();
        let texts: Vec<&str> = paragraphs.iter().map(|paragraph| paragraph.text.as_str()).collect();
        assert_eq!(texts, ["가\n나다", "라\n마"]);
        // An empty comment takes its first paragraph.
        let mut none = Vec::new();
        set_comment_text(&mut none, "새 글\n둘").unwrap();
        assert_eq!(comment_text(&none), "새 글\n둘");
    }

    /// Runs of a paragraph of the editing screen, the 구역·단 정의 left out.
    fn letter_runs(document: &Document, paragraph: &Paragraph) -> Vec<(String, bool)> {
        let shapes = &document.inner.core.document().doc_info.char_shapes;
        let mut runs: Vec<(String, u32)> = Vec::new();
        for (index, letter) in paragraph.text.chars().enumerate().filter(|(_, letter)| !letter.is_control()) {
            let shape = paragraph.char_shape_id_at(index).expect("a 글자 모양");
            if let Some((letters, _)) = runs.last_mut().filter(|(_, last)| *last == shape) {
                letters.push(letter);
            } else {
                runs.push((letter.to_string(), shape));
            }
        }
        runs.into_iter().map(|(letters, shape)| (letters, shapes[shape as usize].bold)).collect()
    }

    fn screen_paragraphs(screen: &Document) -> &[Paragraph] {
        let sections = &screen.inner.core.document().sections;
        assert_eq!(sections.len(), 1, "one section");
        &sections[0].paragraphs
    }

    fn format_of(bytes: &[u8]) -> DocumentFormat {
        if bytes.starts_with(b"PK") { DocumentFormat::Hwpx } else { DocumentFormat::Hwp }
    }

    /// The editing screen (12-17): the comment's paragraphs open as a document of their own with
    /// their 글자·문단 모양; letters typed, made bold and a paragraph divided there come back into
    /// the comment as one edit, keeping the rest of the document, in both formats.
    #[test]
    fn the_editing_screen_holds_the_comment_and_puts_back_what_was_edited() {
        use crate::{CharacterFormat, DocumentEdit, FontWeight, TextRange};
        for (label, bytes) in sources() {
            let mut document = open_document(&bytes).unwrap();
            let comment = found(&document, 0, "설명  뒤끝");
            let (left, centred) = {
                let [one, two] = paragraphs(&document, 0, comment) else { panic!("{label}") };
                (one.para_shape_id, two.para_shape_id)
            };
            let story = document.hidden_comment_story(body(0), comment).unwrap();
            assert_eq!(format_of(&story), if label == "hwpx" { DocumentFormat::Hwpx } else { DocumentFormat::Hwp }, "{label}");
            let mut screen = open_document(&story).unwrap();
            {
                let [one, two] = screen_paragraphs(&screen) else { panic!("{label}: two paragraphs") };
                assert_eq!(letter_runs(&screen, one), [run("더첫줄", false), run("굵게", true)], "{label}");
                assert_eq!(letter_runs(&screen, two), [run("둘째줄", true)], "{label}");
                assert_ne!(one.para_shape_id, two.para_shape_id, "{label}: the second paragraph stays centred");
            }
            assert_eq!(screen.paragraph_text(body(0)).unwrap(), "더첫줄굵게", "{label}");
            // Closing the screen unchanged leaves the comment as it was.
            let mut same = open_document(&bytes).unwrap();
            same.set_hidden_comment_story(body(0), comment, &story).unwrap();
            assert_eq!(same.modify_data(body(0), comment), Some(text("더첫줄굵게\n둘째줄", 0)), "{label}");
            {
                let [one, two] = paragraphs(&same, 0, comment) else { panic!("{label}") };
                assert_eq!(runs(&same, one), [run("더첫줄", false), run("굵게", true)], "{label}");
                assert!(label == "hwp" || [one.para_shape_id, two.para_shape_id] == [left, centred], "{label}");
                assert_ne!(one.para_shape_id, two.para_shape_id, "{label}");
            }
            // Hangul's own files hold no two equal looks: nothing is added to them. (A document
            // that does may get copies once: the engine's merge picks the first of equal ones.)
            if label != "hwp" {
                assert_eq!(same.inner.core.document().doc_info.char_shapes.len(), document.inner.core.document().doc_info.char_shapes.len(), "{label}: no look added");
            }
            // Typed, made bold and divided on the screen.
            screen.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(0), bytes: 0..0 }, replacement: "새 " }).unwrap();
            screen.set_body_character_format(TextRange { paragraph: body(0), bytes: 0.."새".len() }, CharacterFormat { weight: Some(FontWeight::Bold), slant: None }).unwrap();
            screen.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph: body(1), byte: "둘째".len() } }).unwrap();
            let edited = screen.encode(format_of(&story)).unwrap();
            document.set_hidden_comment_story(body(0), comment, &edited).unwrap();
            let check = |document: &Document, label: &str| {
                let comment = found(document, 0, "설명  뒤끝");
                assert_eq!(document.modify_data(body(0), comment), Some(text("새 더첫줄굵게\n둘째\n줄", 0)), "{label}");
                let [one, two, three] = paragraphs(document, 0, comment) else { panic!("{label}") };
                assert_eq!(runs(document, one), [run("새", true), run(" 더첫줄", false), run("굵게", true)], "{label}");
                assert_eq!(runs(document, two), [run("둘째", true)], "{label}");
                assert_eq!(runs(document, three), [run("줄", true)], "{label}");
                let loose = label == "hwp" || label.starts_with("hwp →");
                assert!(loose || [one.para_shape_id, two.para_shape_id, three.para_shape_id] == [left, centred, centred], "{label}");
                assert_eq!(two.para_shape_id, three.para_shape_id, "{label}");
                assert_ne!(one.para_shape_id, two.para_shape_id, "{label}");
                assert_eq!(document.paragraph_text(body(0)).unwrap(), "설명  뒤끝", "{label}");
                // The comment with the table is not touched.
                let table = found(document, 2, "표설명 ");
                assert_eq!(document.modify_data(body(2), table), Some(text("표 앞글\n\n", 1)), "{label}");
            };
            check(&document, label);
            for (label, document) in reopened(&document, label) {
                check(&document, &label);
            }
        }
    }

    /// A comment holding a table opens with the table on the screen and comes back with it.
    #[test]
    fn the_editing_screen_keeps_a_table_in_the_comment() {
        use crate::{DocumentEdit, TextRange};
        for (label, bytes) in sources() {
            let mut document = open_document(&bytes).unwrap();
            let comment = found(&document, 2, "표설명 ");
            let story = document.hidden_comment_story(body(2), comment).unwrap();
            let mut screen = open_document(&story).unwrap();
            let tables = screen_paragraphs(&screen).iter().flat_map(|paragraph| &paragraph.controls)
                .filter(|control| matches!(control, Control::Table(_))).count();
            assert_eq!(tables, 1, "{label}: the table is on the screen");
            screen.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(0), bytes: 0..0 }, replacement: "더 " }).unwrap();
            document.set_hidden_comment_story(body(2), comment, &screen.encode(format_of(&story)).unwrap()).unwrap();
            let check = |document: &Document, label: &str| {
                let comment = found(document, 2, "표설명 ");
                assert_eq!(document.modify_data(body(2), comment), Some(text("더 표 앞글\n\n", 1)), "{label}");
                let cells: Vec<String> = paragraphs(document, 2, comment).iter().flat_map(|paragraph| &paragraph.controls)
                    .filter_map(|control| match control { Control::Table(table) => Some(table), _ => None })
                    .flat_map(|table| &table.cells).flat_map(|cell| &cell.paragraphs).map(|paragraph| paragraph.text.clone()).collect();
                assert!(cells.iter().any(|text| text == "칸글"), "{label}: {cells:?}");
            };
            check(&document, label);
            for (label, document) in reopened(&document, label) {
                check(&document, &label);
            }
        }
    }

    fn text_of(lines: &str, objects: usize) -> ModifyData {
        text(lines, objects)
    }

    /// The 숨은 설명 of a body paragraph that is control `control`.
    fn comment_of(document: &Document, paragraph: usize, control: usize) -> &::rhwp::model::control::HiddenComment {
        let Control::HiddenComment(comment) = &document.inner.core.document().sections[0].paragraphs[paragraph].controls[control] else {
            panic!("not a 숨은 설명");
        };
        comment
    }

    /// The list header a new comment gets is the one Hangul 2024 wrote for the comments it made
    /// (fixture `hangul-comment-index.hwp`, 12-16), the paragraph count aside.
    #[test]
    fn a_new_comment_takes_the_list_header_hangul_writes() {
        let hangul = open_document(include_bytes!("../../tests/fixtures/hangul-comment-index.hwp")).unwrap();
        let control = found(&hangul, 1, "설명 ");
        let stored = comment_of(&hangul, 1, control);
        assert!(stored.paragraphs_beside_header);
        let header = stored.list_header.clone().expect("Hangul's list header");
        assert_eq!(header.len(), super::HANGUL_LIST_HEADER.len(), "{header:?}");
        assert_eq!(header[2..], super::HANGUL_LIST_HEADER[2..], "{header:?}");
    }

    /// 입력 > 주석 > 숨은 설명 (Hangul 2024, 12-17): a new comment holds one empty paragraph in
    /// style 0's 글자·문단 모양 whatever the caret's look, sits at the caret, leaves the text
    /// as it was, and stays through saving in both formats; HWP writes Hangul's list header with
    /// the paragraphs beside it. Text typed at the comment goes after it.
    #[test]
    fn insert_puts_an_empty_comment_at_the_caret_as_hangul_stores_one() {
        use crate::{DocumentEdit, TextRange};
        let blank = {
            let mut document = crate::new_document(crate::NewDocument::default()).unwrap();
            document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(0), bytes: 0..0 }, replacement: "본문 " }).unwrap();
            ("blank", document.encode(DocumentFormat::Hwpx).unwrap())
        };
        for (label, bytes) in sources().into_iter().chain([blank]) {
            let mut document = open_document(&bytes).unwrap();
            let paragraph = if label == "blank" { 0 } else { 1 };
            let text = document.paragraph_text(body(paragraph)).unwrap().to_owned();
            let at = TextPosition { paragraph: body(paragraph), byte: text.len() };
            let target = document.insert_hidden_comment(at).unwrap_or_else(|error| panic!("{label}: {error:?}"));
            assert_eq!((target.kind, target.at), (ModifyKind::HiddenComment, at), "{label}");
            assert_eq!(document.modify_data(body(paragraph), target.control), Some(text_of("", 0)), "{label}");
            assert_eq!(document.paragraph_text(body(paragraph)).unwrap(), text, "{label}");
            let style = document.inner.core.document().doc_info.styles[0].clone();
            {
                let [only] = paragraphs(&document, paragraph, target.control) else { panic!("{label}") };
                assert_eq!((only.style_id, only.para_shape_id, only.char_shape_id_at(0)), (0, style.para_shape_id, Some(u32::from(style.char_shape_id))), "{label}");
            }
            // 고치기 finds it from the caret, and its editing screen opens.
            assert_eq!(document.modify_target(at).map(|found| (found.kind, found.control)), Some((ModifyKind::HiddenComment, target.control)), "{label}");
            assert!(document.hidden_comment_story(body(paragraph), target.control).is_ok(), "{label}");
            // Typing at the caret goes after the comment.
            document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(paragraph), bytes: at.byte..at.byte }, replacement: "끝" })
                .unwrap_or_else(|error| panic!("{label}: typing beside the comment: {error:?}"));
            assert_eq!(document.paragraph_text(body(paragraph)).unwrap(), format!("{text}끝"), "{label}");
            assert_eq!(document.modify_target(at).map(|found| (found.kind, found.at)), Some((ModifyKind::HiddenComment, at)), "{label}: still before 끝");
            for (label, reopened) in reopened(&document, label) {
                assert_eq!(reopened.paragraph_text(body(paragraph)).unwrap(), format!("{text}끝"), "{label}");
                let found = reopened.modify_target(at).unwrap_or_else(|| panic!("{label}: the comment"));
                assert_eq!((found.kind, found.at), (ModifyKind::HiddenComment, at), "{label}");
                assert_eq!(reopened.modify_data(body(paragraph), found.control), Some(text_of("", 0)), "{label}");
                if label.ends_with("Hwp") {
                    let comment = comment_of(&reopened, paragraph, found.control);
                    assert!(comment.paragraphs_beside_header, "{label}");
                    assert_eq!(comment.list_header.as_deref(), Some(&super::HANGUL_LIST_HEADER[..]), "{label}");
                }
            }
        }
    }

    /// In Hangul's own HWP a new comment rewrites only the records of its paragraph: the rest of
    /// the section is saved as Hangul wrote it.
    #[test]
    fn insert_in_hangul_s_hwp_keeps_the_other_records() {
        let mut document = open_document(HWP).unwrap();
        let before = document.encode(DocumentFormat::Hwp).unwrap();
        let at = TextPosition { paragraph: body(1), byte: document.paragraph_text(body(1)).unwrap().len() };
        let target = document.insert_hidden_comment(at).unwrap();
        let reopened = open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        let comment = found(&reopened, 0, "설명  뒤끝");
        assert_eq!(reopened.modify_data(body(0), comment), Some(text_of("더첫줄굵게\n둘째줄", 0)));
        assert_eq!(reopened.modify_target(at).map(|found| (found.kind, found.at, found.control)), Some((ModifyKind::HiddenComment, at, target.control)));
        assert_eq!(reopened.modify_data(body(1), target.control), Some(text_of("", 0)));
        assert_ne!(document.encode(DocumentFormat::Hwp).unwrap(), before);
    }
}
