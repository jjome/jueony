//! Text around fields in a table cell's paragraph (상호 참조, 날짜 코드, 누름틀, 하이퍼링크 …),
//! edited as Hangul 2024 edits it (12-17, a private Hangul with GetPos after each action in a
//! 1×1 table holding 가[참조]나): the caret steps over a 상호 참조 or another code field in one
//! step (positions 0, 1, after the field, end), text typed on its edge goes outside it, Enter
//! splits the paragraph on either side of it, and Delete in front of it (BackSpace behind it)
//! asks "[상호 참조] 를 지울까요?" and takes the whole field away. The caret goes into the text
//! of a 누름틀, 하이퍼링크, memo or 블록 책갈피, and typing there changes the field's text. Hangul
//! has two caret places on such a field's edge, outside and inside (12-17: GetPos 0, 1, 9, 10,
//! 11, 19, 20 over 가[링크]나): a plain edit on the edge is the outside one, and
//! [`EngineDocument::type_into_cell_field`] types at the inside one, into the field. Fields in a
//! nested table's cell take typing around them the same way.
//!
//! The core places new text on a field's edge by its own rules and the paragraph's text offsets
//! carry the fields' marks, so an edit here checks the text and then sets the fields' spans and
//! the offsets to what they must be.

use ::rhwp::model::control::{Control, FieldType};
use ::rhwp::model::paragraph::Paragraph;

use super::*;

/// The UTF-16 units a field's start or end mark takes in the paragraph's text stream.
const MARK: u32 = 8;

/// Whether the caret stands inside a field of this kind, and typing there changes its text.
pub(super) fn caret_enters(kind: FieldType) -> bool {
    matches!(kind, FieldType::ClickHere | FieldType::Hyperlink | FieldType::Memo | FieldType::Bookmark | FieldType::Unknown
        | FieldType::PrivateInfoSecurity)
}

/// Hangul's name for a field the caret steps over, as its 지울까요? question shows it.
pub(super) fn field_label(kind: FieldType) -> &'static str {
    match kind {
        FieldType::CrossRef => "상호 참조",
        FieldType::Date | FieldType::DocDate => "날짜/시간",
        FieldType::Path => "파일 이름",
        FieldType::Summary => "문서 요약",
        FieldType::UserInfo => "사용자 정보",
        FieldType::MailMerge => "메일 머지",
        FieldType::Formula => "계산식",
        FieldType::TableOfContents => "차례",
        FieldType::ClickHere => "누름틀",
        FieldType::Hyperlink => "하이퍼링크",
        FieldType::Memo => "메모",
        FieldType::Bookmark => "책갈피",
        FieldType::PrivateInfoSecurity | FieldType::Unknown => "필드",
    }
}

/// One field of a paragraph: its text scalars, control index and kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Span {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) control: usize,
    pub(super) kind: FieldType,
}

impl Span {
    pub(super) fn whole(&self) -> bool {
        !caret_enters(self.kind)
    }
}

fn width(ch: char) -> u32 {
    if ch == '\t' { MARK } else { ch.len_utf16() as u32 }
}

/// The text stream offset of each character with the fields' marks before it: those of fields
/// ending there, then those starting there.
fn stream_offsets(text: &str, spans: &[(usize, usize)]) -> (Vec<u32>, u32) {
    let marks_at = |index: usize| spans.iter().map(|&(start, end)| u32::from(start == index) + u32::from(end == index)).sum::<u32>();
    let mut unit = 0;
    let mut offsets = Vec::new();
    for (index, ch) in text.chars().enumerate() {
        unit += marks_at(index) * MARK;
        offsets.push(unit);
        unit += width(ch);
    }
    (offsets, unit + marks_at(text.chars().count()) * MARK)
}

/// The fields of a paragraph whose only controls are fields, each over some of its text and
/// apart from the others, with its text offsets as the marks put them; None for any other.
pub(super) fn field_spans(paragraph: &Paragraph) -> Option<Vec<Span>> {
    let count = paragraph.controls.len();
    let length = paragraph.text.chars().count();
    if count == 0 || paragraph.field_ranges.len() != count || has_unmapped_paragraph_metadata(paragraph)
        || paragraph.text.chars().any(|ch| ch.is_control() && ch != '\t')
    {
        return None;
    }
    let mut used = vec![false; count];
    let mut spans = Vec::with_capacity(count);
    for range in &paragraph.field_ranges {
        let Some(Control::Field(field)) = paragraph.controls.get(range.control_idx) else { return None };
        // A 계산식 keeps its own ways: a cell that is only its value is chosen, not typed in, and
        // text around one types into it at its start ([`is_text_with_formula`]).
        if field.field_type == FieldType::Formula {
            return None;
        }
        // Only a 누름틀 may be empty; it shows its prompt then.
        let least = usize::from(field.field_type != FieldType::ClickHere);
        if range.inner_slot_count != 0 || range.start_char_idx + least > range.end_char_idx || range.end_char_idx > length
            || std::mem::replace(&mut used[range.control_idx], true)
        {
            return None;
        }
        spans.push(Span { start: range.start_char_idx, end: range.end_char_idx, control: range.control_idx, kind: field.field_type });
    }
    spans.sort_by_key(|span| span.start);
    if spans.windows(2).any(|pair| pair[0].end > pair[1].start) {
        return None;
    }
    let pairs: Vec<(usize, usize)> = spans.iter().map(|span| (span.start, span.end)).collect();
    (stream_offsets(&paragraph.text, &pairs).0 == paragraph.char_offsets).then_some(spans)
}

/// A cell paragraph [`field_spans`] takes, apart from the one calculation field Hangul's 쉬운
/// 계산식 leaves with text around it, which types into the field at its start.
/// The empty 누름틀 of a paragraph of fields: where each stands (scalars), its ID and its prompt.
pub(super) fn prompts(paragraph: &Paragraph) -> Vec<(usize, u32, String)> {
    field_spans(paragraph).unwrap_or_default().into_iter().filter(|span| span.start == span.end).filter_map(|span| {
        match paragraph.controls.get(span.control) {
            Some(Control::Field(field)) if field.ctrl_id != 0 => {
                Some((span.start, field.field_id, field.guide_text().unwrap_or("").to_owned()))
            }
            _ => None,
        }
    }).collect()
}

pub(super) fn is_field_paragraph(paragraph: &Paragraph) -> bool {
    !is_text_with_formula(paragraph) && field_spans(paragraph).is_some()
}

/// Where the fields go when `start..end` (scalars) becomes `added` characters, or None when the
/// edit reaches into a field the caret steps over, or across a field's edge.
pub(super) fn spans_after_edit(spans: &[Span], start: usize, end: usize, added: usize) -> Option<Vec<Span>> {
    let removed = end - start;
    let shift = |at: usize| at + added - removed;
    spans.iter().map(|span| {
        let moved = if end <= span.start {
            // Before the field, also typed right at its start: the text stays outside it.
            Span { start: shift(span.start), end: shift(span.end), ..*span }
        } else if start >= span.end {
            *span
        } else if !span.whole() && span.start <= start && end <= span.end && !(start == end && (start == span.start || start == span.end)) {
            Span { end: shift(span.end), ..*span }
        } else {
            return None;
        };
        (moved.start < moved.end || moved.start == moved.end && moved.kind == FieldType::ClickHere).then_some(moved)
    }).collect()
}

/// Sets a paragraph's field spans and text offsets after an edit left `text` with `spans` (by
/// control index); its stream length follows the change.
pub(super) fn settle(paragraph: &mut Paragraph, before_units: u32, spans: &[Span]) -> Result<(), EditDocumentError> {
    let failed = EditDocumentError::EditFailed;
    if paragraph.field_ranges.len() != spans.len() {
        return Err(failed);
    }
    for range in &mut paragraph.field_ranges {
        let span = spans.iter().find(|span| span.control == range.control_idx).ok_or(failed)?;
        range.start_char_idx = span.start;
        range.end_char_idx = span.end;
    }
    let pairs: Vec<(usize, usize)> = spans.iter().map(|span| (span.start, span.end)).collect();
    let (offsets, units) = stream_offsets(&paragraph.text, &pairs);
    paragraph.char_offsets = offsets;
    paragraph.char_count = (paragraph.char_count + units).checked_sub(before_units).ok_or(failed)?;
    Ok(())
}

/// After the core split a paragraph with fields or joined one onto another: it moves the fields'
/// spans but leaves their marks out of the text offsets of the paragraph they went to, so the
/// offsets and stream length are made again from the spans (a paragraph's length counts its end
/// mark too).
pub(super) fn resettle(paragraph: &mut Paragraph) {
    let length = paragraph.text.chars().count();
    if paragraph.field_ranges.is_empty() || paragraph.controls.len() != paragraph.field_ranges.len()
        || !paragraph.controls.iter().all(|control| matches!(control, Control::Field(_)))
    {
        return;
    }
    let pairs: Vec<(usize, usize)> = paragraph.field_ranges.iter().map(|range| (range.start_char_idx, range.end_char_idx)).collect();
    if pairs.iter().any(|&(start, end)| start > end || end > length) {
        return;
    }
    let (offsets, units) = stream_offsets(&paragraph.text, &pairs);
    paragraph.char_offsets = offsets;
    paragraph.char_count = units + 1;
}

/// The stream units of a paragraph's text and field marks.
pub(super) fn stream_units(paragraph: &Paragraph, spans: &[Span]) -> u32 {
    let pairs: Vec<(usize, usize)> = spans.iter().map(|span| (span.start, span.end)).collect();
    stream_offsets(&paragraph.text, &pairs).1
}

/// A story paragraph the core edits as a cell's: a body table's cell (`cell` its index) or a
/// 글상자 of a body shape (`cell` 0), with the paragraph's index in it.
#[derive(Clone, Copy, Debug)]
pub(super) struct StoryAt {
    pub(super) section: usize,
    pub(super) host: usize,
    pub(super) control: usize,
    pub(super) cell: usize,
    pub(super) paragraph: usize,
    pub(super) text_box: bool,
}

impl StoryAt {
    pub(super) fn cell(table: TableAddress, cell: usize, paragraph: usize) -> Self {
        Self { section: table.anchor.section, host: table.anchor.paragraph, control: table.control, cell, paragraph, text_box: false }
    }

    pub(super) fn text_box(owner: crate::BodyObjectAddress, paragraph: usize) -> Self {
        Self { section: owner.anchor.section, host: owner.anchor.paragraph, control: owner.control, cell: 0, paragraph, text_box: true }
    }

    pub(super) fn paragraph<'a>(&self, core: &'a DocumentCore) -> Option<&'a Paragraph> {
        let host = core.document().sections.get(self.section)?.paragraphs.get(self.host)?;
        match host.controls.get(self.control)? {
            Control::Table(table) if !self.text_box => table.cells.get(self.cell)?.paragraphs.get(self.paragraph),
            Control::Shape(shape) if self.text_box => shape.drawing()?.text_box.as_ref()?.paragraphs.get(self.paragraph),
            _ => None,
        }
    }

    pub(super) fn paragraph_mut<'a>(&self, core: &'a mut DocumentCore) -> Option<&'a mut Paragraph> {
        let host = core.document_mut().sections.get_mut(self.section)?.paragraphs.get_mut(self.host)?;
        match host.controls.get_mut(self.control)? {
            Control::Table(table) if !self.text_box => table.cells.get_mut(self.cell)?.paragraphs.get_mut(self.paragraph),
            Control::Shape(shape) if self.text_box => shape.drawing_mut()?.text_box.as_mut()?.paragraphs.get_mut(self.paragraph),
            _ => None,
        }
    }
}

/// Where the fields go when `added` characters go in at `at` inside the 누름틀 or link the caret
/// is in on its edge: Hangul 2024 has a caret place inside each edge of such a field as well as
/// outside it (12-17: 0, 1, 9, 10, 11, 19, 20 in 가[링크]나), and text typed at an inside place
/// becomes the field's. The field starting at `at` (`at_start`) or the one ending there grows.
pub(super) fn spans_after_typing_inside(spans: &[Span], at: usize, added: usize, at_start: bool) -> Option<Vec<Span>> {
    let target = spans.iter().position(|span| !span.whole() && if at_start { span.start == at } else { span.end == at })?;
    Some(spans.iter().enumerate().map(|(index, span)| {
        if index == target {
            Span { end: span.end + added, ..*span }
        } else if span.end <= at {
            *span
        } else {
            Span { start: span.start + added, end: span.end + added, ..*span }
        }
    }).collect())
}

/// A paragraph of fields the core edits: a direct cell's or 글상자's, or a nested table cell's.
enum FieldStory<'a> {
    At(StoryAt),
    Nested(&'a crate::NestedCellAddress, &'a [(usize, usize, usize)]),
}

impl FieldStory<'_> {
    fn paragraph<'c>(&self, core: &'c DocumentCore) -> Option<&'c Paragraph> {
        match self {
            Self::At(at) => at.paragraph(core),
            Self::Nested(address, _) => super::nested_cell::resolve_typing(core, address).ok().map(|(paragraph, _)| paragraph),
        }
    }

    fn paragraph_mut<'c>(&self, core: &'c mut DocumentCore) -> Option<&'c mut Paragraph> {
        match self {
            Self::At(at) => at.paragraph_mut(core),
            Self::Nested(address, path) => {
                let host = core.document_mut().sections.get_mut(address.anchor.section)?.paragraphs.get_mut(address.anchor.paragraph)?;
                super::nested_cell::style_leaf_mut(host, path)
            }
        }
    }

    fn delete(&self, core: &mut DocumentCore, start: usize, count: usize) -> Result<(), EditDocumentError> {
        let done = match self {
            Self::At(at) => core.delete_text_in_cell_native(at.section, at.host, at.control, at.cell, at.paragraph, start, count).map(drop),
            Self::Nested(address, path) => core.delete_text_in_cell_by_path(address.anchor.section, address.anchor.paragraph, path, start, count).map(drop),
        };
        done.map_err(|_| EditDocumentError::EditFailed)
    }

    fn insert(&self, core: &mut DocumentCore, start: usize, text: &str) -> Result<(), EditDocumentError> {
        let done = match self {
            Self::At(at) => core.insert_text_in_cell_native(at.section, at.host, at.control, at.cell, at.paragraph, start, text).map(drop),
            Self::Nested(address, path) => core.insert_text_in_cell_by_path(address.anchor.section, address.anchor.paragraph, path, start, text).map(drop),
        };
        done.map_err(|_| EditDocumentError::EditFailed)
    }
}

/// Replaces `bytes` of a story paragraph of fields with `replacement`: typed on a field's edge it
/// goes outside, unless `inside` names the edge the caret is inside of (`Some(true)` the start of
/// the field there, `Some(false)` its end); inside a 누름틀 or link it becomes the field's text; an
/// edit into a field the caret steps over is refused. Gives whether anything changed.
fn edit_field_story(
    core: &mut DocumentCore, story: FieldStory<'_>, bytes: Range<usize>, replacement: &str, inside: Option<bool>,
) -> Result<bool, EditDocumentError> {
    let unsupported = EditDocumentError::UnsupportedContent;
    let failed = EditDocumentError::EditFailed;
    let paragraph = story.paragraph(core).ok_or(EditDocumentError::ParagraphNotFound)?;
    if !is_field_paragraph(paragraph) {
        return Err(unsupported);
    }
    let spans = field_spans(paragraph).ok_or(unsupported)?;
    let (before, selected) = replacement_source(&paragraph.text, &bytes, replacement)?;
    if selected == replacement {
        return Ok(false);
    }
    let start = before.chars().count();
    let count = selected.chars().count();
    let added = replacement.chars().count();
    let after = match inside {
        Some(at_start) if count == 0 => spans_after_typing_inside(&spans, start, added, at_start),
        Some(_) => None,
        None => spans_after_edit(&spans, start, start + count, added),
    }.ok_or(unsupported)?;
    let before_units = stream_units(paragraph, &spans);
    let mut expected = paragraph.text.clone();
    expected.replace_range(bytes, replacement);
    if count != 0 {
        story.delete(core, start, count)?;
    }
    if added != 0 {
        story.insert(core, start, replacement)?;
    }
    let paragraph = story.paragraph_mut(core).ok_or(failed)?;
    if paragraph.text != expected {
        return Err(failed);
    }
    settle(paragraph, before_units, &after)?;
    if field_spans(paragraph) != Some(sorted(after)) {
        return Err(failed);
    }
    Ok(true)
}

/// Replaces text around fields in a cell's or 글상자's paragraph: typed on a field's edge it goes
/// outside, inside a 누름틀 or link it becomes the field's text; an edit into a field the caret
/// steps over is refused. Gives whether anything changed.
pub(super) fn replace_field_story_text(
    core: &mut DocumentCore, at: StoryAt, bytes: Range<usize>, replacement: &str,
) -> Result<bool, EditDocumentError> {
    edit_field_story(core, FieldStory::At(at), bytes, replacement, None)
}

/// [`replace_field_story_text`] in a nested table's cell paragraph at `address` (`path` its
/// native path), or typing at the inside edge `inside` of a field there.
pub(super) fn type_nested_field_text(
    core: &mut DocumentCore, address: &crate::NestedCellAddress, path: &[(usize, usize, usize)], bytes: Range<usize>,
    replacement: &str, inside: Option<bool>,
) -> Result<bool, EditDocumentError> {
    edit_field_story(core, FieldStory::Nested(address, path), bytes, replacement, inside)
}

/// [`replace_field_story_text`] in a body table's cell.
pub(super) fn replace_field_cell_text(
    core: &mut DocumentCore, range: CellTextRange, replacement: &str,
) -> Result<AppliedCellEdit, EditDocumentError> {
    let target = range.paragraph;
    let cell_index = resolve_typing_cell_paragraph(core, target)?.index;
    let caret = CellTextPosition { paragraph: target, byte: range.bytes.start + replacement.len() };
    let changed = replace_field_story_text(core, StoryAt::cell(target.table, cell_index, target.paragraph), range.bytes, replacement)?;
    Ok(AppliedCellEdit { changed, caret })
}

fn sorted(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by_key(|span| span.start);
    spans
}

impl EngineDocument {
    /// The fields of a table cell's paragraph: their bytes, whether the caret steps over them
    /// whole, and Hangul's name for them. Empty for a paragraph without fields.
    pub(crate) fn cell_fields(&self, target: CellParagraph) -> Result<Vec<crate::CellField>, ReadDocumentError> {
        let resolved = resolve_typing_cell_paragraph(&self.core, target).map_err(|_| ReadDocumentError::ParagraphNotFound)?;
        let paragraph = resolved.paragraph;
        if !is_field_paragraph(paragraph) {
            return Ok(Vec::new());
        }
        let spans = field_spans(paragraph).unwrap_or_default();
        let bytes = |scalar: usize| paragraph.text.char_indices().map(|(byte, _)| byte).chain([paragraph.text.len()]).nth(scalar);
        Ok(spans.iter().filter_map(|span| Some(crate::CellField {
            bytes: bytes(span.start)?..bytes(span.end)?,
            whole: span.whole(),
            label: field_label(span.kind),
        })).collect())
    }

    /// The empty 누름틀 in the cells of body tables, each with its prompt.
    pub(crate) fn empty_cell_field_guides(&self) -> Vec<(CellTextPosition, String)> {
        let mut guides = Vec::new();
        for (section, body) in self.core.document().sections.iter().enumerate() {
            for (index, owner) in body.paragraphs.iter().enumerate() {
                for (control, object) in owner.controls.iter().enumerate() {
                    let Control::Table(table) = object else { continue };
                    let table_address = crate::TableAddress { anchor: BodyParagraph { section, paragraph: index }, control };
                    for cell in &table.cells {
                        for (number, paragraph) in cell.paragraphs.iter().enumerate().filter(|(_, paragraph)| !paragraph.field_ranges.is_empty()) {
                            for (scalar, _, guide) in prompts(paragraph).into_iter().filter(|(_, _, guide)| !guide.is_empty()) {
                                let byte = paragraph.text.chars().take(scalar).map(char::len_utf8).sum();
                                let target = CellParagraph { table: table_address, row: cell.row, column: cell.col, paragraph: number };
                                guides.push((CellTextPosition { paragraph: target, byte }, guide));
                            }
                        }
                    }
                }
            }
        }
        guides
    }

    /// Text typed where an empty 누름틀 stands in a cell fills it; None where there is none.
    pub(super) fn type_at_cell_prompt(&mut self, range: &CellTextRange, text: &str) -> Result<Option<AppliedCellEdit>, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let target = range.paragraph;
        let resolved = resolve_typing_cell_paragraph(&self.core, target)?;
        let found = prompts(resolved.paragraph);
        if found.is_empty() {
            return Ok(None);
        }
        let scalar = resolved.paragraph.text.get(..range.bytes.start).ok_or(InvalidRange)?.chars().count();
        let at = found.iter().find(|(place, _, _)| *place == scalar).filter(|_| range.bytes.is_empty() && !text.is_empty());
        let Some((_, id, _)) = at else { return Ok(None) };
        let id = *id;
        if text.chars().any(char::is_control) || resolved.cell.cell_protect()
            || self.core.collect_all_fields().iter().filter(|info| info.field.field_id == id).count() != 1
        {
            return Err(UnsupportedContent);
        }
        let mut expected = resolved.paragraph.text.clone();
        expected.insert_str(range.bytes.start, text);
        self.atomic_edit(|core| {
            core.set_field_value_by_id(id, text).map_err(|_| EditFailed)?;
            let filled = resolve_typing_cell_paragraph(core, target)?.paragraph;
            (filled.text == expected && prompts(filled).iter().all(|(_, other, _)| *other != id)).then_some(()).ok_or(EditFailed)
        })?;
        Ok(Some(AppliedCellEdit { changed: true, caret: CellTextPosition { paragraph: target, byte: range.bytes.start + text.len() } }))
    }

    /// Typing at the cell caret `at` standing inside the edge of a 누름틀 or link: the start of
    /// the field beginning there (`at_start`) or the end of the one ending there. The text
    /// becomes the field's, as in Hangul 2024; gives the caret after it.
    pub(crate) fn type_into_cell_field(&mut self, at: CellTextPosition, at_start: bool, text: &str) -> Result<CellTextPosition, EditDocumentError> {
        if text.is_empty() || text.chars().any(|ch| ch.is_control() && ch != '\t') {
            return Err(EditDocumentError::InvalidRange);
        }
        let target = at.paragraph;
        let resolved = resolve_typing_cell_paragraph(&self.core, target)?;
        if resolved.cell.cell_protect() || resolved.cell.field_name.is_some() {
            return Err(EditDocumentError::UnsupportedContent);
        }
        let story = StoryAt::cell(target.table, resolved.index, target.paragraph);
        self.atomic_edit(|core| edit_field_story(core, FieldStory::At(story), at.byte..at.byte, text, Some(at_start)))?;
        Ok(CellTextPosition { paragraph: target, byte: at.byte + text.len() })
    }

    /// 지움 for the field the caret steps over right before (`back`) or after the cell caret: the
    /// field and its text go, as one edit; the caret stays where the field started.
    pub(crate) fn delete_cell_field(&mut self, at: CellTextPosition, back: bool) -> Result<CellTextPosition, EditDocumentError> {
        let unsupported = EditDocumentError::UnsupportedContent;
        let failed = EditDocumentError::EditFailed;
        let target = at.paragraph;
        let resolved = resolve_typing_cell_paragraph(&self.core, target)?;
        let cell_index = resolved.index;
        let paragraph = resolved.paragraph;
        if !is_field_paragraph(paragraph) {
            return Err(unsupported);
        }
        let spans = field_spans(paragraph).ok_or(unsupported)?;
        let scalar = paragraph.text.get(..at.byte).ok_or(EditDocumentError::InvalidRange)?.chars().count();
        let span = *spans.iter().find(|span| if back { span.end == scalar } else { span.start == scalar }).ok_or(unsupported)?;
        let field_id = match paragraph.controls.get(span.control) {
            Some(Control::Field(field)) => field.field_id,
            _ => return Err(failed),
        };
        let removed_bytes = {
            let indices: Vec<usize> = paragraph.text.char_indices().map(|(byte, _)| byte).chain([paragraph.text.len()]).collect();
            indices[span.start]..indices[span.end]
        };
        let mut expected = paragraph.text.clone();
        expected.replace_range(removed_bytes.clone(), "");
        let left: Vec<(u32, usize, usize)> = spans.iter().filter(|other| other.control != span.control).filter_map(|other| {
            let Some(Control::Field(field)) = paragraph.controls.get(other.control) else { return None };
            let length = span.end - span.start;
            let shift = |at: usize| if at >= span.end { at - length } else { at };
            Some((field.field_id, shift(other.start), shift(other.end)))
        }).collect();
        let story = StoryAt::cell(target.table, cell_index, target.paragraph);
        self.atomic_edit(|core| {
            // The core takes 누름틀 away whole; the field is one for that moment, and every other
            // 누름틀 of the paragraph is not, so the core cannot take another one.
            let kinds: Vec<(u32, FieldType)> = {
                let paragraph = story.paragraph_mut(core).ok_or(failed)?;
                let mut kinds = Vec::new();
                for item in &mut paragraph.controls {
                    if let Control::Field(field) = item {
                        kinds.push((field.field_id, field.field_type));
                        field.field_type = if field.field_id == field_id { FieldType::ClickHere } else { FieldType::Unknown };
                    }
                }
                kinds
            };
            core.remove_field_at_in_cell(story.section, story.host, story.control, story.cell, story.paragraph, span.start + 1, story.text_box)
                .map_err(|_| failed)?;
            let paragraph = story.paragraph_mut(core).ok_or(failed)?;
            for item in &mut paragraph.controls {
                if let Control::Field(field) = item {
                    field.field_type = kinds.iter().find(|(id, _)| *id == field.field_id).map(|(_, kind)| *kind).ok_or(failed)?;
                }
            }
            if paragraph.text != expected {
                return Err(failed);
            }
            let mut found: Vec<(u32, usize, usize)> = paragraph.field_ranges.iter().filter_map(|range| match paragraph.controls.get(range.control_idx) {
                Some(Control::Field(field)) => Some((field.field_id, range.start_char_idx, range.end_char_idx)),
                _ => None,
            }).collect();
            let mut wanted = left.clone();
            found.sort_unstable();
            wanted.sort_unstable();
            if found != wanted || paragraph.controls.len() != left.len() {
                return Err(failed);
            }
            if !left.is_empty() && field_spans(paragraph).is_none() {
                return Err(failed);
            }
            Ok(CellTextPosition { paragraph: target, byte: removed_bytes.start })
        })
    }
}

#[cfg(test)]
#[path = "cell_fields_tests.rs"]
mod tests;
