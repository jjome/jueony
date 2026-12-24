//! 상호 참조 (Ctrl+K,R) to a 표, 그림, 수식, 각주, 미주, 개요 heading or 책갈피, as Hangul 2024
//! writes it.
//!
//! Hangul 2024 (12-15, a private COM instance; its own document with a captioned table, picture
//! and equation, a footnote, an endnote, a 개요 1 heading and a bookmark): every reference is a
//! CROSSREF field whose command is `?대상;종류;내용;0;0;`. A 책갈피 is named by its name, the rest
//! by `#` and the instance ID of the table, picture or equation (HWPX `id`), the note (`instId`)
//! or the heading paragraph (`hp:p id`). Its HWPX parameters name the same command, `RefPath`
//! `?대상;`, `RefType` `TARGET_TABLE` … `TARGET_BOOKMARK` and `RefContentType` for the code.
//! 참조 내용 lists 쪽 번호, 번호, 캡션 내용 (개요 내용) and 위/아래 for a 표, 그림, 수식 and 개요;
//! 쪽 번호, 번호 and 위/아래 for a 각주, whose 위/아래 Hangul writes as code 2
//! (`OBJECT_TYPE_CONTENTS`, showing 위); 쪽 번호 and 번호 for a 미주. A 표 shows `1` for 번호 and
//! `표 1 표글` for 캡션 내용, a heading `1.` and `첫 제목`. 참조 대상 선택 lists every table
//! (`표 1 표글`, a table without a caption as `표 2`), `1) 각주글` and `1.첫 제목`. 상호 참조
//! 고치기 changes the kind, content and target of the field in place (its field ID stays), and
//! one 되돌리기 takes the change back. A command whose ID names nothing of its kind shows `?`.
//!
//! Targets everywhere (12-16, the same way; a table whose cell holds a heading, a bookmark, a
//! footnote and a captioned table, a 글상자 holding the same, a table after 새 번호 7, a
//! footnote after 새 번호 5, a table without a caption between two captioned ones, a 블록
//! 책갈피): 참조 대상 선택 lists the tables in cells and text boxes with the body's, numbered
//! in document order (`표 1 표글`, `표 2 속표글` in the cell, `표 3 상자표글` in the 글상자,
//! `표 4 둘째표글`, `표 7 셋째표글`), a table without a caption taking a number too (`표 1`,
//! `표 2`, `표 3 뒤표글`), and 새 번호 setting the next one. The footnotes read 1 (cell), 2
//! (글상자) and 5, the headings `1.`, `2.` (cell) and `3.` (글상자). A 블록 책갈피 is named like
//! a 책갈피 and also has 책갈피 내용 (code 2, `OBJECT_TYPE_CONTENTS`), showing the text it
//! spans; code 2 on a plain 책갈피 shows `?`.
//!
//! Numbered targets in cells and text boxes (12-16, a cell and a 글상자 each holding a heading,
//! a captioned picture, a captioned equation and an endnote, then the same in the body): the
//! pictures, equations and endnotes count 1 (cell), 2 (글상자), 3 (body); the 글상자's 개요 1
//! heading reads `3.`, its 개요 2 heading `가.`, and the body's heading after it `4.` — the
//! text box's headings count on with the body's, as drawn too.
//!
//! When the shown text follows its target (12-16): when the document opens and when it is
//! saved (the help adds printing, 미리 보기 and following a reference's link), not while it is
//! edited. A file whose heading was changed outside Hangul opened with the new heading in its
//! reference (the reference's paragraph three letters longer, by `GetPos`) and was not marked
//! changed. Two more letters typed into the heading left the reference's paragraph as long as
//! it was, through moving about and 되돌리기; `SaveAs` made it two letters longer, and the
//! file held the new text. A footnote, a table and a page break put before the targets
//! likewise showed in the number, caption and page of the next file saved (or text exported).

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};

use ::rhwp::model::control::{AutoNumberType, Control, Field, FieldType, Parameter, ParameterList};
use ::rhwp::model::document::Document as Model;
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::model::shape::ShapeObject;

use super::EngineDocument;
use crate::{BodyParagraph, CrossReferenceTarget, DocumentFormat, EditDocumentError, ModifyData, ReferencePlace, StoryParagraph, TextPosition};

/// 참조 대상 종류 for a 책갈피, a 개요 heading and a 각주.
pub(crate) const BOOKMARK: u8 = 6;
const OUTLINE: u8 = 5;
const FOOTNOTE: u8 = 3;

/// The kinds' names, in Hangul's order.
const KIND_NAMES: [&str; 7] = ["표", "그림", "수식", "각주", "미주", "개요", "책갈피"];

/// `RefType` for each kind.
const REF_TYPES: [&str; 7] = [
    "TARGET_TABLE", "TARGET_PICTURE", "TARGET_EQUATION", "TARGET_FOOTNOTE", "TARGET_ENDNOTE", "TARGET_OUTLINE", "TARGET_BOOKMARK",
];

/// `RefContentType` for each content code.
const REFERENCE_CONTENTS: [&str; 4] = ["OBJECT_TYPE_PAGE", "OBJECT_TYPE_NUMBER", "OBJECT_TYPE_CONTENTS", "OBJECT_TYPE_UPDOWNPOS"];

/// IDs Jueony gives targets that have none start here, below the IDs Hangul marks paragraphs
/// with (0x80000000) and far above the counters the engine numbers new objects with.
const FIRST_GIVEN_ID: u32 = 0x1000_0001;

/// 참조 내용 code 2: 캡션 내용, 개요 내용, a 각주's 위/아래, a 블록 책갈피's 책갈피 내용.
const TEXT: u8 = 2;

/// The 참조 내용 codes for `kind`, in its dialog's order. A 책갈피 has 책갈피 내용 (2) only when
/// it is a 블록 책갈피.
pub(crate) fn contents(kind: u8) -> &'static [u8] {
    match kind {
        0..=2 | OUTLINE | BOOKMARK => &[0, 1, 2, 3],
        FOOTNOTE => &[0, 1, 2],
        4 => &[0, 1],
        _ => &[],
    }
}

fn plain(text: &str, limit: usize) -> bool {
    text.chars().count() <= limit && !text.chars().any(char::is_control)
}

/// A target in another document is named by the file's path, `?` and the target there, as
/// Hangul 2024's `RefPath` names it (12-17/12-18); a target here names no path.
pub(crate) fn split_document(target: &str) -> (Option<&str>, &str) {
    match target.rfind('?') {
        Some(at) => (Some(&target[..at]), &target[at + 1..]),
        None => (None, target),
    }
}

/// The path as Hangul writes it in a command: its `:` behind `\` (`C\:\…\other.hwp`).
fn escaped_path(path: &str) -> String {
    path.replace(':', "\\:")
}

/// The part of a command before the kind: `?대상`, or the escaped path, `?` and the target.
fn command_head(target: &str) -> String {
    match split_document(target) {
        (Some(path), inner) => format!("{}?{inner}", escaped_path(path)),
        (None, inner) => format!("?{inner}"),
    }
}

/// The ID Hangul 2024 marks a heading paragraph with: nonzero and below 0x80000000. Hangul
/// (12-18) sets the top bit on a paragraph that stops being a heading, gives every heading
/// without such an ID a new one when it opens a file, and leaves a reference to the old one
/// showing `?`.
fn heading_id(id: u32) -> bool {
    id != 0 && id < 0x8000_0000
}

/// Whether a reference can be written: a known kind and content, a 책갈피 name Hangul accepts
/// or `#` and a nonzero ID, and one line of shown text. A target in another document has the
/// file's path in front (one line, no `;`).
pub(crate) fn valid(kind: u8, content: u8, target: &str, shown: &str) -> bool {
    let (path, target) = split_document(target);
    if path.is_some_and(|path| path.trim().is_empty() || !plain(path, 260) || path.contains(';')) {
        return false;
    }
    let target_ok = if kind == BOOKMARK {
        !target.trim().is_empty() && target.trim() == target && plain(target, 100) && !target.contains([';', '?', '#'])
    } else {
        target.strip_prefix('#').and_then(|id| id.parse::<u32>().ok()).is_some_and(|id| id != 0)
            && target[1..].bytes().all(|byte| byte.is_ascii_digit())
    };
    contents(kind).contains(&content) && target_ok && plain(shown, 256)
}

/// Hangul's command for a reference; `tail` is what follows the content (`0;0;`).
pub(crate) fn command(kind: u8, content: u8, target: &str, tail: &str) -> String {
    format!("{};{kind};{content};{tail}", command_head(target))
}

/// The HWPX parameters a reference names its command with, as `(name, value)`.
pub(crate) fn named_values(kind: u8, content: u8, target: &str, command: &str) -> [(&'static str, String); 4] {
    [
        ("Command", command.to_owned()),
        ("RefPath", format!("{};", command_head(target))),
        ("RefType", REF_TYPES[usize::from(kind)].to_owned()),
        ("RefContentType", REFERENCE_CONTENTS[usize::from(content)].to_owned()),
    ]
}

/// HWPX `RefOpenType` for 연결 문서 열기 (the command's fifth part): Hangul 2024 (12-18) wrote
/// these three for 0, 1 and 2.
pub(crate) const OPEN_TYPES: [&str; 3] = ["HWPHYPERLINK_JUMP_CURRENTTAB", "HWPHYPERLINK_JUMP_NEWTAB", "HWPHYPERLINK_JUMP_NEWWINDOW"];

/// The eight parameters Hangul 2024 writes for a new reference, in its order.
fn parameters(kind: u8, content: u8, target: &str, command: &str, link: bool, open: u8) -> ParameterList {
    let string = |name: &str, value: String| Parameter::String { name: Some(name.to_owned()), value, preserve_space: false };
    let mut items = vec![
        Parameter::Boolean { name: Some("Fiexde".to_owned()), value: true, lexical: Some("1".to_owned()) },
        Parameter::Integer { name: Some("Prop".to_owned()), value: 0 },
    ];
    items.extend(named_values(kind, content, target, command).into_iter().map(|(name, value)| string(name, value)));
    items.push(Parameter::Boolean { name: Some("RefHyperLink".to_owned()), value: link, lexical: Some(link.to_string()) });
    items.push(string("RefOpenType", OPEN_TYPES[usize::from(open.min(2))].to_owned()));
    ParameterList { name: Some(String::new()), items }
}

/// Where a target's ID is kept: a heading paragraph, a control of a body paragraph, or the
/// `holder`th paragraph or control [`walk`] meets in its section (inside a table cell, a
/// 글상자, a caption or a note).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    Paragraph(BodyParagraph),
    Control(BodyParagraph, usize),
    Nested { section: usize, holder: usize },
}

impl Place {
    pub(crate) fn section(self) -> usize {
        match self {
            Place::Paragraph(at) | Place::Control(at, _) => at.section,
            Place::Nested { section, .. } => section,
        }
    }
}

/// Where something stands: its section, the way [`walk`] takes to its paragraph list (none for
/// the body), the paragraph in that list and the byte in it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Spot {
    section: usize,
    path: Vec<Step>,
    paragraph: usize,
    byte: usize,
}

impl Spot {
    /// Whether a target at `self` is 위 a reference at `from` (Hangul 2024, 12-16). In one
    /// paragraph list it is when it stands before it. Between a table cell's or 글상자's list
    /// and another, Hangul compares the paragraphs' numbers in their own lists alone: a body
    /// bookmark in paragraph 0 is 아래 a reference in a cell's paragraph 0 and 위 one in its
    /// paragraph 1, and a body reference after the table finds the cell's bookmarks 위.
    fn above(&self, from: &Spot) -> bool {
        if self.section != from.section {
            return self.section < from.section;
        }
        if self.path == from.path {
            // A target at the very place of the reference stands in front of it: Hangul 2024 shows 위
            // for a reference put right behind a footnote's mark (12-24).
            return (self.paragraph, self.byte) <= (from.paragraph, from.byte);
        }
        self.paragraph < from.paragraph
    }
}

/// A listed target, and the ID it gets when a reference to it goes in (it has none yet, or
/// shares its ID with one listed before it).
struct Listed {
    target: CrossReferenceTarget,
    place: Option<Place>,
    give: Option<u32>,
    spot: Spot,
}

/// A 상호 참조 anywhere in a section: in a body paragraph (`path` empty) or in a paragraph of a
/// table cell, 글상자, caption or note, which [`walk`] reaches by `path`.
struct FoundReference {
    section: usize,
    path: Vec<Step>,
    paragraph: usize,
    control: usize,
    field_id: u32,
    /// Where its text starts in its paragraph, in bytes.
    start: usize,
    spot: Spot,
    /// Where it stands in the body: itself, or the body's control it is inside.
    anchor: TextPosition,
    data: ModifyData,
}

/// One step from a paragraph into a story it holds: the paragraph, its control and which of
/// the control's stories.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Step {
    paragraph: usize,
    control: usize,
    story: usize,
}

/// How deep the walk follows tables in tables, as the engine's own queries do.
const MAX_DEPTH: usize = 8;

fn shape_stories<'a>(shape: &'a ShapeObject, stories: &mut Vec<&'a [Paragraph]>) {
    match shape {
        ShapeObject::Group(group) => {
            for child in &group.children {
                shape_stories(child, stories);
            }
            stories.extend(group.caption.as_ref().map(|caption| caption.paragraphs.as_slice()));
        }
        ShapeObject::Picture(picture) => stories.extend(picture.caption.as_ref().map(|caption| caption.paragraphs.as_slice())),
        _ => {
            let Some(drawing) = shape.drawing() else { return };
            stories.extend(drawing.text_box.as_ref().map(|text_box| text_box.paragraphs.as_slice()));
            stories.extend(drawing.caption.as_ref().map(|caption| caption.paragraphs.as_slice()));
        }
    }
}

/// The paragraph lists a control holds, in document order: a table's cells and its caption, a
/// 글상자's text, a caption, a note's text.
fn stories(control: &Control) -> Vec<&[Paragraph]> {
    let mut stories: Vec<&[Paragraph]> = Vec::new();
    match control {
        Control::Table(table) => {
            stories.extend(table.cells.iter().map(|cell| cell.paragraphs.as_slice()));
            stories.extend(table.caption.as_ref().map(|caption| caption.paragraphs.as_slice()));
        }
        Control::Picture(picture) => stories.extend(picture.caption.as_ref().map(|caption| caption.paragraphs.as_slice())),
        Control::Equation(equation) => stories.extend(equation.caption.as_ref().map(|caption| caption.paragraphs.as_slice())),
        Control::Shape(shape) => shape_stories(shape, &mut stories),
        Control::Footnote(note) => stories.push(&note.paragraphs),
        Control::Endnote(note) => stories.push(&note.paragraphs),
        _ => {}
    }
    stories
}

fn shape_stories_mut<'a>(shape: &'a mut ShapeObject, stories: &mut Vec<&'a mut Vec<Paragraph>>) {
    match shape {
        ShapeObject::Group(group) => {
            for child in &mut group.children {
                shape_stories_mut(child, stories);
            }
            stories.extend(group.caption.as_mut().map(|caption| &mut caption.paragraphs));
        }
        ShapeObject::Picture(picture) => stories.extend(picture.caption.as_mut().map(|caption| &mut caption.paragraphs)),
        _ => {
            let Some(drawing) = shape.drawing_mut() else { return };
            stories.extend(drawing.text_box.as_mut().map(|text_box| &mut text_box.paragraphs));
            stories.extend(drawing.caption.as_mut().map(|caption| &mut caption.paragraphs));
        }
    }
}

/// [`stories`], to change.
fn stories_mut(control: &mut Control) -> Vec<&mut Vec<Paragraph>> {
    let mut stories: Vec<&mut Vec<Paragraph>> = Vec::new();
    match control {
        Control::Table(table) => {
            stories.extend(table.cells.iter_mut().map(|cell| &mut cell.paragraphs));
            stories.extend(table.caption.as_mut().map(|caption| &mut caption.paragraphs));
        }
        Control::Picture(picture) => stories.extend(picture.caption.as_mut().map(|caption| &mut caption.paragraphs)),
        Control::Equation(equation) => stories.extend(equation.caption.as_mut().map(|caption| &mut caption.paragraphs)),
        Control::Shape(shape) => shape_stories_mut(shape, &mut stories),
        Control::Footnote(note) => stories.push(&mut note.paragraphs),
        Control::Endnote(note) => stories.push(&mut note.paragraphs),
        _ => {}
    }
    stories
}

/// Every paragraph and control of `paragraphs` and of the stories they hold, in document
/// order: `meet` gets the way in, the paragraph and, for a control, its index. A control is
/// met before what it holds.
fn walk<'a>(paragraphs: &'a [Paragraph], path: &mut Vec<Step>, meet: &mut dyn FnMut(&[Step], usize, &'a Paragraph, Option<usize>)) {
    for (index, paragraph) in paragraphs.iter().enumerate() {
        meet(path, index, paragraph, None);
        for (control, item) in paragraph.controls.iter().enumerate() {
            meet(path, index, paragraph, Some(control));
            if path.len() >= MAX_DEPTH {
                continue;
            }
            for (story, inner) in stories(item).into_iter().enumerate() {
                path.push(Step { paragraph: index, control, story });
                walk(inner, path, meet);
                path.pop();
            }
        }
    }
}

/// The paragraph `path` and `paragraph` lead to.
fn paragraph_mut<'a>(paragraphs: &'a mut Vec<Paragraph>, path: &[Step], paragraph: usize) -> Option<&'a mut Paragraph> {
    let mut list = paragraphs;
    for step in path {
        let current = list;
        let control = current.get_mut(step.paragraph)?.controls.get_mut(step.control)?;
        list = stories_mut(control).into_iter().nth(step.story)?;
    }
    list.get_mut(paragraph)
}

/// [`paragraph_mut`], to read.
fn paragraph_ref<'a>(paragraphs: &'a [Paragraph], path: &[Step], paragraph: usize) -> Option<&'a Paragraph> {
    let mut list = paragraphs;
    for step in path {
        let control = list.get(step.paragraph)?.controls.get(step.control)?;
        list = stories(control).into_iter().nth(step.story)?;
    }
    list.get(paragraph)
}

fn paragraph_id(paragraph: &Paragraph) -> u32 {
    paragraph.raw_header_extra.get(6..10).map_or(0, |bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// The kind a 새 번호 renumbers: 표, 그림, 수식, 각주 or 미주 (쪽 번호 is no target).
fn counted_kind(number: AutoNumberType) -> Option<usize> {
    Some(match number {
        AutoNumberType::Table => 0,
        AutoNumberType::Picture => 1,
        AutoNumberType::Equation => 2,
        AutoNumberType::Footnote => 3,
        AutoNumberType::Endnote => 4,
        _ => return None,
    })
}

/// Where control `control` stands in its paragraph's text, in bytes.
fn control_byte(paragraph: &Paragraph, control: usize) -> usize {
    paragraph.control_text_positions().get(control).map_or(0, |&scalar| scalar_byte(&paragraph.text, scalar))
}

fn control_id(control: &Control) -> Option<u32> {
    Some(match control {
        Control::Table(table) => table.common.instance_id,
        Control::Picture(picture) => picture.common.instance_id,
        Control::Equation(equation) => equation.common.instance_id,
        Control::Footnote(note) => note.instance_id,
        Control::Endnote(note) => note.instance_id,
        Control::Shape(shape) => shape.common().instance_id,
        _ => return None,
    })
}

/// Gives the target at `place` the instance ID `id`.
pub(crate) fn give_id(model: &mut Model, place: Place, id: u32) -> Result<(), EditDocumentError> {
    let section = model.sections.get_mut(place.section()).ok_or(EditDocumentError::InvalidRange)?;
    let (path, index, control) = match place {
        Place::Paragraph(at) => (Vec::new(), at.paragraph, None),
        Place::Control(at, control) => (Vec::new(), at.paragraph, Some(control)),
        Place::Nested { holder, .. } => {
            // The way to what the walk met `holder`th, as the list numbered it.
            let mut count = 0;
            let mut found = None;
            walk(&section.paragraphs, &mut Vec::new(), &mut |path, index, _, control| {
                if count == holder {
                    found = Some((path.to_vec(), index, control));
                }
                count += 1;
            });
            found.ok_or(EditDocumentError::InvalidRange)?
        }
    };
    let paragraph = paragraph_mut(&mut section.paragraphs, &path, index).ok_or(EditDocumentError::InvalidRange)?;
    match control {
        None => {
            // HWP keeps it at bytes 6..10 of the PARA_HEADER tail, HWPX as `hp:p id`.
            if paragraph.raw_header_extra.len() < 10 {
                paragraph.raw_header_extra.resize(10, 0);
            }
            paragraph.raw_header_extra[6..10].copy_from_slice(&id.to_le_bytes());
        }
        Some(control) => match paragraph.controls.get_mut(control) {
            Some(Control::Table(table)) => table.common.instance_id = id,
            Some(Control::Picture(picture)) => picture.common.instance_id = id,
            Some(Control::Equation(equation)) => equation.common.instance_id = id,
            Some(Control::Footnote(note)) => note.instance_id = id,
            Some(Control::Endnote(note)) => note.instance_id = id,
            _ => return Err(EditDocumentError::InvalidRange),
        },
    }
    Ok(())
}

/// The type, command and shown text of every field in body paragraph `at`, in order.
fn fields_of(document: &EngineDocument, at: BodyParagraph) -> Vec<(FieldType, String, String)> {
    super::body_paragraph(&document.core, at).map(paragraph_fields).unwrap_or_default()
}

/// The type, command and shown text of every field in `paragraph`, in order.
fn paragraph_fields(paragraph: &Paragraph) -> Vec<(FieldType, String, String)> {
    paragraph.field_ranges.iter().filter_map(|range| {
        let Some(Control::Field(field)) = paragraph.controls.get(range.control_idx) else { return None };
        let shown: String = paragraph.text.chars().skip(range.start_char_idx)
            .take(range.end_char_idx.saturating_sub(range.start_char_idx)).collect();
        Some((field.field_type, field.command.clone(), shown))
    }).collect()
}

fn scalar_byte(text: &str, scalar: usize) -> usize {
    text.char_indices().map(|(byte, _)| byte).nth(scalar).unwrap_or(text.len())
}

/// The first paragraph of a caption or note as Hangul shows it, with `number` where its 번호
/// is. The engine's text holds a space in the number's place (`표   표글` for `표 1 표글`).
fn numbered_text(paragraphs: &[Paragraph], number: &str) -> String {
    let Some(paragraph) = paragraphs.first() else { return String::new() };
    let positions = paragraph.control_text_positions();
    let mut text = paragraph.text.clone();
    let mut numbers: Vec<usize> = paragraph.controls.iter().enumerate()
        .filter(|(_, control)| matches!(control, Control::AutoNumber(_)))
        .filter_map(|(index, _)| positions.get(index).copied()).collect();
    numbers.sort_unstable();
    for scalar in numbers.into_iter().rev() {
        let byte = scalar_byte(&text, scalar);
        if text[byte..].starts_with(' ') {
            text.replace_range(byte..byte + 1, number);
        } else {
            text.insert_str(byte, number);
        }
    }
    text
}

/// Other documents' targets by path, each file read once while references are shown: None for
/// a file that cannot be read.
type OtherDocuments = RefCell<HashMap<String, Option<Vec<CrossReferenceTarget>>>>;

/// The file a reference names: an absolute path, or a path starting with `.` (`.\other.hwpx`,
/// `..\x\other.hwpx`, `./sub/other.hwpx`) taken from the document's `folder`. Hangul 2024
/// (12-18) read those from the folder of the document it saved, and found nothing at a path
/// without its folder or a leading `.` (`other.hwpx`, `sub\other.hwpx`, even with the file
/// there).
pub(crate) fn other_document_path(path: &str, folder: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
    use std::path::{Component, Path};
    let named = Path::new(path);
    if named.is_absolute() {
        return Some(named.to_path_buf());
    }
    if !matches!(named.components().next(), Some(Component::CurDir | Component::ParentDir)) {
        return None;
    }
    let mut whole = folder?.to_path_buf();
    for part in named.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                whole.pop();
            }
            Component::Normal(name) => whole.push(name),
            _ => return None,
        }
    }
    Some(whole)
}

/// The targets another document offers ([`EngineDocument::file_cross_reference_targets`]),
/// read from its file ([`other_document_path`]). Hangul 2024 (12-18) found nothing at a path
/// without its folder (the file beside the document as well) and showed `?`; so does a file
/// that is gone.
pub(crate) fn read_other_document(path: &str, folder: Option<&std::path::Path>) -> Option<Vec<CrossReferenceTarget>> {
    let bytes = std::fs::read(other_document_path(path, folder)?).ok()?;
    Some(EngineDocument::open(&bytes).ok()?.file_cross_reference_targets())
}

/// What a reference at `from` shows of `target` in the document at `path`, as Hangul 2024
/// showed it when it opened or made such a reference (12-17/12-18): the target's page there,
/// its number, its text, or 위 when its paragraph's number there is smaller than the
/// reference's here (the paragraphs alone are compared, as between a cell and the body), and
/// `?` when the file or the target is not there.
#[allow(clippy::too_many_arguments)]
fn other_document_text(
    others: &OtherDocuments, folder: Option<&std::path::Path>, path: &str, from: &Spot, kind: u8, content: u8, target: &str,
) -> String {
    let mut others = others.borrow_mut();
    let list = others.entry(path.to_owned()).or_insert_with(|| read_other_document(path, folder));
    let Some(found) = list.as_ref().and_then(|list| list.iter().find(|item| item.kind == kind && item.target == target)) else {
        return "?".to_owned();
    };
    let above = (found.at.paragraph.section, found.at.paragraph.paragraph) < (from.section, from.paragraph);
    match (kind, content) {
        (_, 0) => found.page.to_string(),
        (_, 1) => found.number.clone(),
        (FOOTNOTE, TEXT) | (_, 3) => (if above { "위" } else { "아래" }).to_owned(),
        (BOOKMARK, TEXT) if !found.block => "?".to_owned(),
        (_, TEXT) => found.text.clone(),
        _ => "?".to_owned(),
    }
}

impl EngineDocument {
    fn listed(&self) -> Vec<Listed> {
        let document = self.core.document();
        let mut kinds: [Vec<Listed>; 7] = Default::default();
        let mut used = BTreeSet::new();
        // 표, 그림, 수식, 각주 and 미주 count on through the document, in cells and text boxes too,
        // a table without a caption taking a number; 새 번호 sets the next one.
        let starts = &document.doc_properties;
        let mut counts = [
            starts.table_start_num, starts.picture_start_num, starts.equation_start_num, starts.footnote_start_num, starts.endnote_start_num,
        ].map(|start| u32::from(start.saturating_sub(1)));
        // The paragraphs inside controls by the way to them: where the walk met them and their ID.
        let mut nested: HashMap<(usize, Vec<Step>, usize), (usize, u32)> = HashMap::new();
        for (section, body) in document.sections.iter().enumerate() {
            let starts = &body.section_def;
            for (kind, start) in [(0, starts.table_num), (1, starts.picture_num), (2, starts.equation_num)] {
                if start > 0 {
                    counts[kind] = u32::from(start) - 1;
                }
            }
            let mut holder = 0;
            walk(&body.paragraphs, &mut Vec::new(), &mut |path, index, paragraph, control| {
                let met = holder;
                holder += 1;
                let Some(control) = control else {
                    used.insert(paragraph_id(paragraph));
                    nested.insert((section, path.to_vec(), index), (met, paragraph_id(paragraph)));
                    return;
                };
                let item = &paragraph.controls[control];
                used.extend(control_id(item));
                // Where it stands in the body: itself, or the body control it is inside.
                let (anchor, outer) = path.first().map_or((index, control), |step| (step.paragraph, step.control));
                let anchor = BodyParagraph { section, paragraph: anchor };
                let at = || TextPosition { paragraph: anchor, byte: body.paragraphs.get(anchor.paragraph).map_or(0, |owner| control_byte(owner, outer)) };
                let spot = Spot { section, path: path.to_vec(), paragraph: index, byte: control_byte(paragraph, control) };
                let place = if path.is_empty() { Place::Control(anchor, control) } else { Place::Nested { section, holder: met } };
                let (kind, caption, note) = match item {
                    Control::Table(table) => (0, table.caption.as_ref(), None),
                    Control::Picture(picture) => (1, picture.caption.as_ref(), None),
                    Control::Equation(equation) => (2, equation.caption.as_ref(), None),
                    Control::Footnote(note) => (3, None, Some((&note.paragraphs, note.number_shape, note.user_char, note.before_decoration_letter, note.after_decoration_letter))),
                    Control::Endnote(note) => (4, None, Some((&note.paragraphs, note.number_shape, note.user_char, note.before_decoration_letter, note.after_decoration_letter))),
                    Control::NewNumber(number) => {
                        if let Some(kind) = counted_kind(number.number_type) {
                            counts[kind] = u32::from(number.number.saturating_sub(1));
                        }
                        return;
                    }
                    Control::Bookmark(bookmark) => {
                        let name = bookmark.name.clone();
                        kinds[usize::from(BOOKMARK)].push(Listed {
                            target: CrossReferenceTarget { kind: BOOKMARK, target: name.clone(), label: name.clone(), number: name.clone(), text: name, at: at(), block: false, page: 0 },
                            place: None,
                            give: None,
                            spot: spot.clone(),
                        });
                        return;
                    }
                    // A 블록 책갈피 is a field around its text.
                    Control::Field(field) if field.field_type == FieldType::Bookmark => {
                        let name = field.ctrl_data_name.clone().filter(|name| !name.is_empty()).unwrap_or_else(|| field.command.clone());
                        let text = paragraph.field_ranges.iter().find(|range| range.control_idx == control).map(|range| {
                            paragraph.text.chars().skip(range.start_char_idx).take(range.end_char_idx.saturating_sub(range.start_char_idx)).collect()
                        }).unwrap_or_default();
                        kinds[usize::from(BOOKMARK)].push(Listed {
                            target: CrossReferenceTarget { kind: BOOKMARK, target: name.clone(), label: name.clone(), number: name, text, at: at(), block: true, page: 0 },
                            place: None,
                            give: None,
                            spot: spot.clone(),
                        });
                        return;
                    }
                    _ => return,
                };
                counts[kind] += 1;
                let ordinal = counts[kind];
                let (label, number, text) = match note {
                    Some((paragraphs, shape, user, before, after)) => {
                        let ordinal = u16::try_from(ordinal).unwrap_or(u16::MAX);
                        // The note's own number is drawn in front of its text; the list shows
                        // its marker there instead (`1) 각주글`).
                        let body = numbered_text(paragraphs, "");
                        let marker = ::rhwp::model::footnote::note_marker_text(ordinal, shape, user, before, after);
                        let symbol = char::from_u32(u32::from(user)).unwrap_or('\0');
                        let number = ::rhwp::model::footnote::format_note_number(ordinal, shape, symbol);
                        (format!("{marker}{body}"), number, body.trim().to_owned())
                    }
                    None => {
                        let number = ordinal.to_string();
                        let caption = caption.map(|caption| numbered_text(&caption.paragraphs, &number).trim().to_owned()).unwrap_or_default();
                        // Without a caption 캡션 내용 shows the row too (`표 2`).
                        let label = if caption.is_empty() { format!("{} {number}", KIND_NAMES[kind]) } else { caption };
                        (label.clone(), number, label)
                    }
                };
                let id = control_id(item).unwrap_or(0);
                kinds[kind].push(Listed {
                    target: CrossReferenceTarget { kind: kind as u8, target: id.to_string(), label, number, text, at: at(), block: false, page: 0 },
                    place: Some(place),
                    give: None,
                    spot,
                });
            });
        }
        // 개요 headings in the body, in table cells and in text boxes, numbered as they are drawn
        // (a 글상자's heading counts on with the body's, 12-16).
        let outline: serde_json::Value = self.core.get_outline_targets_native().ok()
            .and_then(|json| serde_json::from_str(&json).ok()).unwrap_or_default();
        for item in outline["outline"].as_array().map_or(&[][..], Vec::as_slice) {
            let (Some(section), Some(index)) = (item["section"].as_u64(), item["paragraph"].as_u64()) else { continue };
            let anchor = BodyParagraph { section: section as usize, paragraph: index as usize };
            let Some(paragraph) = super::body_paragraph(&self.core, anchor) else { continue };
            let number = item["number"].as_str().unwrap_or("").to_owned();
            let title = item["title"].as_str().unwrap_or("").trim().to_owned();
            if title.is_empty() {
                continue;
            }
            // In a cell or a text box: the engine names the way down from the body's control,
            // a text box by the place of its story among the control's ([`stories`]).
            let (place, id, byte, spot) = match item.get("cellPath").and_then(serde_json::Value::as_array) {
                None if item.get("controlIndex").is_some() => continue,
                None => {
                    let spot = Spot { section: anchor.section, path: Vec::new(), paragraph: anchor.paragraph, byte: 0 };
                    (Place::Paragraph(anchor), paragraph_id(paragraph), 0, spot)
                }
                Some(cells) => {
                    let mut path = Vec::new();
                    let mut inner = anchor.paragraph;
                    for cell in cells {
                        let field = |name: &str| cell[name].as_u64().map(|value| value as usize);
                        let (Some(control), Some(story), Some(next)) = (field("controlIndex"), field("cellIndex"), field("cellParaIndex")) else { break };
                        path.push(Step { paragraph: inner, control, story });
                        inner = next;
                    }
                    let Some(outer) = path.first().map(|step| step.control).filter(|_| path.len() == cells.len()) else { continue };
                    let Some(&(holder, id)) = nested.get(&(anchor.section, path.clone(), inner)) else { continue };
                    let spot = Spot { section: anchor.section, path, paragraph: inner, byte: 0 };
                    (Place::Nested { section: anchor.section, holder }, id, control_byte(paragraph, outer), spot)
                }
            };
            kinds[usize::from(OUTLINE)].push(Listed {
                target: CrossReferenceTarget {
                    kind: OUTLINE, target: id.to_string(), label: format!("{number}{title}"),
                    number, text: title, at: TextPosition { paragraph: anchor, byte }, block: false, page: 0,
                },
                place: Some(place),
                give: None,
                spot,
            });
        }
        // `#` and the ID; a target without one, or sharing one listed before it, is named by
        // the ID it will be given.
        let mut seen = BTreeSet::new();
        let mut next = FIRST_GIVEN_ID;
        let mut listed: Vec<Listed> = kinds.into_iter().flatten().collect();
        for entry in &mut listed {
            if entry.place.is_none() {
                continue;
            }
            let mut id: u32 = entry.target.target.parse().unwrap_or(0);
            // A heading's ID is one Hangul keeps (below 0x80000000); one with the top bit set
            // is a former heading's, which Hangul replaces when it opens the file (12-18).
            let without = if entry.target.kind == OUTLINE { !heading_id(id) } else { id == 0 };
            if without || !seen.insert(id) {
                while used.contains(&next) || seen.contains(&next) {
                    next += 1;
                }
                id = next;
                seen.insert(id);
                entry.give = Some(id);
            }
            entry.target.target = format!("#{id}");
        }
        listed
    }

    /// The page `at` is on, from 1. The caret cannot stand in a paragraph that holds a picture
    /// or an equation as a character, or a field, so such a paragraph is found on the page it
    /// starts on (Hangul's file `hangul-cross-reference-boxes` has its paragraph of the body's
    /// picture, equation and endnote start page 2, which Jueony read as 1 before, 12-16).
    fn page_of(&self, at: TextPosition) -> u32 {
        if let Ok(rect) = self.caret_rect(at) {
            return rect.page_index + 1;
        }
        self.core.get_page_of_position_native(at.paragraph.section, at.paragraph.paragraph).ok()
            .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok())
            .and_then(|answer| answer["page"].as_u64())
            .map_or(1, |page| u32::try_from(page).unwrap_or(u32::MAX - 1) + 1)
    }

    /// See `Document::set_reference_folder`.
    pub(crate) fn set_reference_folder(&self, folder: Option<&std::path::Path>) {
        if let Ok(mut held) = self.reference_folder.lock() {
            *held = folder.map(std::path::Path::to_path_buf);
        }
    }

    fn reference_folder(&self) -> Option<std::path::PathBuf> {
        self.reference_folder.lock().ok().and_then(|held| held.clone())
    }

    pub(crate) fn cross_reference_targets(&self) -> Vec<CrossReferenceTarget> {
        self.listed().into_iter().map(|entry| CrossReferenceTarget { page: self.page_of(entry.target.at), ..entry.target }).collect()
    }

    /// Whether `content` is one the dialog offers for `target`: 책갈피 내용 only for a 블록
    /// 책갈피 (Hangul turns it into 책갈피 이름 when a plain 책갈피 is chosen).
    pub(crate) fn reference_content_fits(&self, kind: u8, content: u8, target: &str) -> bool {
        if kind != BOOKMARK || content != TEXT {
            return true;
        }
        match split_document(target) {
            (Some(path), inner) => read_other_document(path, self.reference_folder().as_deref()).is_some_and(|list| list.iter().any(|item| item.kind == BOOKMARK && item.block && item.target == inner)),
            (None, _) => self.listed().iter().any(|entry| entry.target.kind == BOOKMARK && entry.target.block && entry.target.target == target),
        }
    }

    /// What a reference standing at `from` shows for `content` of `target`, one of `targets`
    /// (Hangul 2024, 12-16): the page it is on, its number (a 책갈피's name), its caption or
    /// text (a table without a caption its row, a plain 책갈피 `?`), or 위 when it stands
    /// before the reference and 아래 otherwise. None when nothing listed is named.
    ///
    /// A `#` ID that names no heading but another paragraph shows that paragraph as Hangul 2024
    /// does (12-18): its page, `?` for 번호, its text and 위/아래; an ID nothing has shows `?`.
    /// A target in another document is read from its file (see [`other_document_text`]).
    fn shown_text(&self, targets: &[Listed], others: &OtherDocuments, from: &Spot, kind: u8, content: u8, target: &str) -> Option<String> {
        if let (Some(path), inner) = split_document(target) {
            return Some(other_document_text(others, self.reference_folder().as_deref(), path, from, kind, content, inner));
        }
        let listed = targets.iter().find(|item| item.target.kind == kind && item.target.target == target)
            .map(|item| (item.target.clone(), item.spot.clone()));
        let found = match listed {
            Some(found) => found,
            None if kind == OUTLINE => match self.paragraph_target(target) {
                Some(found) => found,
                None => return Some("?".to_owned()),
            },
            None => return None,
        };
        let (found, spot) = found;
        Some(match (kind, content) {
            (_, 0) => self.page_of(found.at).to_string(),
            (_, 1) => found.number.clone(),
            (FOOTNOTE, TEXT) | (_, 3) => (if spot.above(from) { "위" } else { "아래" }).to_owned(),
            (BOOKMARK, TEXT) if !found.block => "?".to_owned(),
            (_, TEXT) => found.text.clone(),
            _ => return None,
        })
    }

    /// The paragraph a `#` ID names that is no listed heading: anywhere in the body, a table
    /// cell, 글상자, caption or note, with `?` for its 번호 (Hangul 2024, 12-18). None for an ID
    /// Hangul does not keep or no paragraph has.
    fn paragraph_target(&self, target: &str) -> Option<(CrossReferenceTarget, Spot)> {
        let id: u32 = target.strip_prefix('#')?.parse().ok()?;
        if !heading_id(id) {
            return None;
        }
        let mut found = None;
        for (section, body) in self.core.document().sections.iter().enumerate() {
            walk(&body.paragraphs, &mut Vec::new(), &mut |path, index, paragraph, control| {
                if found.is_some() || control.is_some() || paragraph_id(paragraph) != id {
                    return;
                }
                let at = match path.first() {
                    None => TextPosition { paragraph: BodyParagraph { section, paragraph: index }, byte: 0 },
                    Some(step) => TextPosition {
                        paragraph: BodyParagraph { section, paragraph: step.paragraph },
                        byte: body.paragraphs.get(step.paragraph).map_or(0, |owner| control_byte(owner, step.control)),
                    },
                };
                let text: String = paragraph.text.chars().filter(|ch| !ch.is_control()).collect();
                let text = text.trim().to_owned();
                found = Some((
                    CrossReferenceTarget { kind: OUTLINE, target: target.to_owned(), label: text.clone(), number: "?".to_owned(), text, at, block: false, page: 0 },
                    Spot { section, path: path.to_vec(), paragraph: index, byte: 0 },
                ));
            });
            if found.is_some() {
                break;
            }
        }
        found
    }

    pub(crate) fn cross_reference_text(&self, from: TextPosition, kind: u8, content: u8, target: &str) -> Option<String> {
        let from = Spot { section: from.paragraph.section, path: Vec::new(), paragraph: from.paragraph.paragraph, byte: from.byte };
        let others = OtherDocuments::default();
        contents(kind).contains(&content).then(|| self.shown_text(&self.listed(), &others, &from, kind, content, target)).flatten()
    }

    /// What this document offers a reference from another one (상호 참조's 파일): its targets
    /// that have their ID already (Hangul would give the others new ones when it opens the file,
    /// 12-18), with their pages.
    pub(crate) fn file_cross_reference_targets(&self) -> Vec<CrossReferenceTarget> {
        self.listed().into_iter().filter(|entry| entry.give.is_none())
            .map(|entry| CrossReferenceTarget { page: self.page_of(entry.target.at), ..entry.target }).collect()
    }

    /// Whether `target` of `kind` is one a reference may name: listed here, or listed by the
    /// other document it names.
    fn names_listed(&self, kind: u8, target: &str) -> bool {
        match split_document(target) {
            (Some(path), inner) => read_other_document(path, self.reference_folder().as_deref()).is_some_and(|list| list.iter().any(|item| item.kind == kind && item.target == inner)),
            (None, _) => kind == BOOKMARK || self.cross_reference_targets().iter().any(|item| item.kind == kind && item.target == target),
        }
    }

    /// The 하이퍼링크로 연결 reference whose text holds byte `at` of a body paragraph: its bytes
    /// and where its target stands in the body (or in the other document it names).
    pub(crate) fn linked_cross_reference_at(&self, at: TextPosition) -> Option<(std::ops::Range<usize>, ReferencePlace)> {
        let paragraph = super::body_paragraph(&self.core, at.paragraph)?;
        paragraph.field_ranges.iter().find_map(|range| {
            let Some(Control::Field(field)) = paragraph.controls.get(range.control_idx) else { return None };
            if field.field_type != FieldType::CrossRef || !super::modify_data::reference_linked(&field.command) {
                return None;
            }
            let bytes = scalar_byte(&paragraph.text, range.start_char_idx)..scalar_byte(&paragraph.text, range.end_char_idx);
            if !bytes.contains(&at.byte) {
                return None;
            }
            let (target, kind, _) = super::modify_data::parse_reference(&field.command)?;
            if let (Some(path), inner) = split_document(&target) {
                let folder = self.reference_folder();
                let at = read_other_document(path, folder.as_deref())
                    .and_then(|list| list.into_iter().find(|item| item.kind == kind && item.target == inner)).map(|item| item.at);
                // A path from the document's folder leads to the whole path.
                let whole = other_document_path(path, folder.as_deref()).map_or_else(|| path.to_owned(), |whole| whole.display().to_string());
                let open = super::modify_data::reference_open(&field.command);
                return Some((bytes, ReferencePlace::OtherDocument { path: whole, at, open }));
            }
            let place = self.listed().into_iter().find(|entry| entry.target.kind == kind && entry.target.target == target).map(|entry| entry.target.at)
                .or_else(|| (kind == OUTLINE).then(|| self.paragraph_target(&target)).flatten().map(|(found, _)| found.at));
            Some((bytes, place.map_or(ReferencePlace::Gone, ReferencePlace::Here)))
        })
    }

    /// Every reference of the document, in the body and in table cells, 글상자, captions and
    /// notes, in the order [`walk`] meets them.
    fn references(&self) -> Vec<FoundReference> {
        let mut found = Vec::new();
        for (section, body) in self.core.document().sections.iter().enumerate() {
            walk(&body.paragraphs, &mut Vec::new(), &mut |path, index, paragraph, control| {
                if control.is_some() {
                    return;
                }
                for range in &paragraph.field_ranges {
                    let Some(Control::Field(field)) = paragraph.controls.get(range.control_idx) else { continue };
                    if field.field_type != FieldType::CrossRef {
                        continue;
                    }
                    let Some((target, kind, content)) = super::modify_data::parse_reference(&field.command) else { continue };
                    let Some(shown) = super::modify_data::field_text(paragraph, range.control_idx) else { continue };
                    let start = scalar_byte(&paragraph.text, range.start_char_idx);
                    let spot = Spot { section, path: path.to_vec(), paragraph: index, byte: start };
                    let anchor = match path.first() {
                        None => TextPosition { paragraph: BodyParagraph { section, paragraph: index }, byte: start },
                        Some(step) => TextPosition {
                            paragraph: BodyParagraph { section, paragraph: step.paragraph },
                            byte: body.paragraphs.get(step.paragraph).map_or(0, |owner| control_byte(owner, step.control)),
                        },
                    };
                    found.push(FoundReference {
                        section, path: path.to_vec(), paragraph: index, control: range.control_idx, field_id: field.field_id, start, spot, anchor,
                        data: ModifyData::CrossReference {
                            kind, content, target, shown, link: super::modify_data::reference_linked(&field.command), open: super::modify_data::reference_open(&field.command),
                        },
                    });
                }
            });
        }
        found
    }

    /// The references whose shown text no longer says what their target is, and what each
    /// should show.
    fn stale_references(&self) -> Vec<(FoundReference, String)> {
        let found = self.references();
        if found.is_empty() {
            return Vec::new();
        }
        let targets = self.listed();
        let others = OtherDocuments::default();
        found.into_iter().filter_map(|reference| {
            let ModifyData::CrossReference { kind, content, target, shown, .. } = &reference.data else { return None };
            // A reference to something that is not listed (but for a heading, see
            // [`Self::shown_text`]) keeps what it shows.
            let now = self.shown_text(&targets, &others, &reference.spot, *kind, *content, target)?;
            (now != *shown && valid(*kind, *content, target, &now)).then_some((reference, now))
        }).collect()
    }

    /// Whether a reference shows something its target no longer is.
    pub(crate) fn cross_references_are_stale(&self) -> bool {
        !self.stale_references().is_empty()
    }

    /// Makes every reference, in the body and in table cells and 글상자, show what its target is
    /// now, as Hangul does when it opens, saves or prints a document (12-16). Returns each
    /// change: where the shown text started before any of them, and its length in bytes before
    /// and after; a reference inside a table or 글상자 is reported where that control stands in
    /// the body, with no change of length (the body's text stays). A reference that cannot be
    /// written again (its section is Hangul's own HWP the engine cannot rebuild) stays as it is.
    pub(crate) fn refresh_cross_references(&mut self) -> Vec<(TextPosition, usize, usize)> {
        let mut changes = Vec::new();
        // A reference in front of another in its paragraph moves it, but not its control.
        for (reference, now) in self.stale_references() {
            let ModifyData::CrossReference { kind, content, target, shown, link, open } = reference.data.clone() else { continue };
            if reference.path.is_empty() {
                let at = BodyParagraph { section: reference.section, paragraph: reference.paragraph };
                let lengths = (shown.len(), now.len());
                let wanted = ModifyData::CrossReference { kind, content, target, shown: now, link, open };
                if self.set_modify_data(at, reference.control, &wanted) == Ok(true) {
                    changes.push((TextPosition { paragraph: at, byte: reference.start }, lengths.0, lengths.1));
                }
            } else if self.refresh_nested_reference(&reference, &now).is_ok() {
                changes.push((reference.anchor, 0, 0));
            }
        }
        changes
    }

    /// Makes a reference in a cell, 글상자, caption or note show `now`, as one edit; its field
    /// keeps everything else. Hangul's own HWP section keeps its stored records but for the
    /// paragraph that changed, or the reference stays as it is.
    fn refresh_nested_reference(&mut self, reference: &FoundReference, now: &str) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let FoundReference { section, ref path, paragraph, control, field_id, .. } = *reference;
        let owner = self.core.document().sections.get(section).and_then(|body| paragraph_ref(&body.paragraphs, path, paragraph)).ok_or(InvalidRange)?;
        let Some(Control::Field(field)) = owner.controls.get(control) else { return Err(InvalidRange) };
        let properties = field.properties;
        let kept = super::modify_data::stored_before(&self.core, section)?;
        let shows = |core: &::rhwp::DocumentCore| {
            core.document().sections.get(section).and_then(|body| paragraph_ref(&body.paragraphs, path, paragraph))
                .and_then(|owner| super::modify_data::field_text(owner, control)).is_some_and(|text| text == now)
        };
        self.atomic_edit(|core| {
            // The engine finds a field by its ID; it must find this one.
            core.set_field_value_by_id(field_id, now).map_err(|_| UnsupportedContent)?;
            if !shows(core) {
                return Err(UnsupportedContent);
            }
            let mut staged = core.document().clone();
            let body = staged.sections.get_mut(section).ok_or(EditFailed)?;
            let Some(Control::Field(field)) = paragraph_mut(&mut body.paragraphs, path, paragraph).and_then(|owner| owner.controls.get_mut(control)) else {
                return Err(EditFailed);
            };
            // Writing the text marks the field filled; the reference stays as it was.
            field.properties = properties;
            body.raw_stream = None;
            core.set_document(staged);
            if let Some(before) = &kept {
                if !super::modify_data::keep_stored(core, section, before, None) {
                    return Err(UnsupportedContent);
                }
            }
            shows(core).then_some(()).ok_or(EditFailed)
        })
    }

    /// The ID to give for a reference to `target` of `kind`: None when it has one (or is a
    /// 책갈피). A target that is not listed is refused unless it is `unchanged` (what the
    /// reference names already).
    pub(crate) fn reference_target_id(&self, kind: u8, target: &str, unchanged: bool) -> Result<Option<(Place, u32)>, EditDocumentError> {
        // A target in another document keeps the ID its file gives it.
        if split_document(target).0.is_some() {
            return if unchanged || self.names_listed(kind, target) { Ok(None) } else { Err(EditDocumentError::InvalidRange) };
        }
        if kind == BOOKMARK {
            return Ok(None);
        }
        match self.listed().into_iter().find(|entry| entry.target.kind == kind && entry.target.target == target) {
            Some(entry) => Ok(entry.give.zip(entry.place).map(|(id, place)| (place, id))),
            None if unchanged => Ok(None),
            None => Err(EditDocumentError::InvalidRange),
        }
    }

    pub(crate) fn insert_cross_reference(
        &mut self, at: TextPosition, kind: u8, content: u8, target: &str, shown: &str, link: bool, open: u8,
    ) -> Result<TextPosition, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        if !valid(kind, content, target, shown) || !self.reference_content_fits(kind, content, target) {
            return Err(InvalidRange);
        }
        let give = self.reference_target_id(kind, target, false)?;
        let BodyParagraph { section, paragraph } = at.paragraph;
        // Giving an ID writes the target's section again from the model; it must come back whole.
        if let Some((place, _)) = give {
            let original = self.core.document().sections.get(place.section()).ok_or(InvalidRange)?;
            if !super::preservation::raw_section_is_rewritten(original, &super::preservation::copy_section_model(original)) {
                return Err(UnsupportedContent);
            }
        }
        let text = &self.core.document().sections.get(section).ok_or(InvalidRange)?.paragraphs.get(paragraph).ok_or(InvalidRange)?.text;
        let char_offset = text.get(..at.byte).ok_or(InvalidRange)?.chars().count();
        let wanted = ModifyData::CrossReference { kind, content, target: target.to_owned(), shown: shown.to_owned(), link, open: open.min(2) };
        let command = command(kind, content, target, &format!("{};{};", u8::from(link), open.min(2)));
        // The reference must survive every format the document could be saved in before it.
        let savable: Vec<DocumentFormat> = [DocumentFormat::Hwp, DocumentFormat::Hwpx].into_iter()
            .filter(|format| self.encode(*format).is_ok()).collect();
        let others = fields_of(self, at.paragraph);
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| -> Result<TextPosition, EditDocumentError> {
            // The target takes its ID first, while its place is the one it was listed at.
            if let Some((place, id)) = give {
                let mut staged = self.core.document().clone();
                give_id(&mut staged, place, id)?;
                staged.sections.get_mut(place.section()).ok_or(EditFailed)?.raw_stream = None;
                self.core.set_document(staged);
            }
            // The engine puts in a 누름틀, which takes the text and becomes the reference.
            // Its ID is new, so the engine's field text edit names it alone, wherever other fields
            // stand in the paragraph.
            let field_id = self.atomic_edit(|core| {
                let reply = core.insert_click_here_field_at(section, paragraph, char_offset, "", "", "", false).map_err(|_| UnsupportedContent)?;
                let reply: serde_json::Value = serde_json::from_str(&reply).map_err(|_| EditFailed)?;
                let field_id = reply["fieldId"].as_u64().and_then(|id| u32::try_from(id).ok()).ok_or(EditFailed)?;
                if !shown.is_empty() {
                    core.set_field_value_by_id(field_id, shown).map_err(|_| UnsupportedContent)?;
                }
                Ok(field_id)
            })?;
            let mut staged = self.core.document().clone();
            let body = staged.sections.get_mut(section).ok_or(EditFailed)?;
            let owner = body.paragraphs.get_mut(paragraph).ok_or(EditFailed)?;
            let control = owner.controls.iter()
                .position(|item| matches!(item, Control::Field(field) if field.field_id == field_id)).ok_or(EditFailed)?;
            let Some(Control::Field(field)) = owner.controls.get_mut(control) else { return Err(EditFailed) };
            *field = Field {
                field_type: FieldType::CrossRef,
                ctrl_id: ::rhwp::parser::tags::FIELD_CROSSREF,
                command: command.clone(),
                // Hangul's HWP references carry 0x2 (12-15); its HWPX names no such flag.
                properties: 0x2,
                field_id: field.field_id,
                // Hangul 2024 writes the field code as the fieldid (12-24).
                instance_id: Some(::rhwp::parser::tags::FIELD_CROSSREF),
                parameters: parameters(kind, content, target, &command, link, open),
                ..Default::default()
            };
            body.raw_stream = None;
            self.core.set_document(staged);
            let check = |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
                // Found from its place: a file read again orders the paragraph's controls by
                // where they stand. A footnote may stand at the same place, in front of it.
                let found = super::body_paragraph(&candidate.core, at.paragraph).and_then(|owner| {
                    owner.field_ranges.iter().filter(|range| range.start_char_idx == char_offset)
                        .filter_map(|range| candidate.modify_data(at.paragraph, range.control_idx))
                        .find(|data| *data == wanted)
                });
                let listed = candidate.names_listed(kind, target);
                // The paragraph's other fields keep their text. The engine's save can run a new
                // field into another one (right against its end, or before a field or note of a
                // paragraph from an HWP file); such a reference is refused.
                let mut fields = fields_of(candidate, at.paragraph);
                let new = fields.iter().position(|field| *field == (FieldType::CrossRef, command.clone(), shown.to_owned()));
                let others_kept = new.map(|index| fields.remove(index)).is_some() && fields == others;
                (found.as_ref() == Some(&wanted) && listed && others_kept).then_some(()).ok_or(EditFailed)
            };
            check(self)?;
            for format in &savable {
                let reopened = EngineDocument::open(&self.encode(*format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?;
                // It is read from the same folder as this one.
                reopened.set_reference_folder(self.reference_folder().as_deref());
                check(&reopened)?;
            }
            Ok(TextPosition { paragraph: at.paragraph, byte: at.byte + shown.len() })
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result
    }

    /// 상호 참조's 넣기 with the caret in a body table's cell or a 글상자: the reference goes in at
    /// `byte` of that paragraph as in the body, as one edit, and must come back from every
    /// format the document could be saved in. Gives the caret byte right after it.
    pub(crate) fn insert_story_cross_reference(
        &mut self, story: StoryParagraph, byte: usize, kind: u8, content: u8, target: &str, shown: &str, link: bool, open: u8,
    ) -> Result<usize, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, ParagraphNotFound, RecoveryFailed, UnsupportedContent};
        if !valid(kind, content, target, shown) || !self.reference_content_fits(kind, content, target) {
            return Err(InvalidRange);
        }
        let (section, parent, owner, cell, index, text_box) = match story {
            StoryParagraph::Cell(at) => {
                let table = super::body_table(&self.core, at.table).ok_or(ParagraphNotFound)?;
                let (cell, _) = super::caret_cell(table, at.row, at.column)?;
                (at.table.anchor.section, at.table.anchor.paragraph, at.table.control, cell, at.paragraph, false)
            }
            StoryParagraph::TextBox { owner, paragraph } => {
                let holds_text = matches!(
                    super::body_paragraph(&self.core, owner.anchor).and_then(|host| host.controls.get(owner.control)),
                    Some(Control::Shape(shape)) if !matches!(shape.as_ref(), ShapeObject::Group(_) | ShapeObject::Picture(_))
                        && shape.drawing().is_some_and(|drawing| drawing.text_box.is_some())
                );
                if !holds_text {
                    return Err(ParagraphNotFound);
                }
                (owner.anchor.section, owner.anchor.paragraph, owner.control, 0, paragraph, true)
            }
            _ => return Err(UnsupportedContent),
        };
        // A cell is its table's story of that number; a 글상자's text its shape's first story.
        let path = [Step { paragraph: parent, control: owner, story: cell }];
        let read = |document: &EngineDocument| -> Option<Paragraph> {
            document.core.document().sections.get(section).and_then(|body| paragraph_ref(&body.paragraphs, &path, index)).cloned()
        };
        let paragraph = read(self).ok_or(ParagraphNotFound)?;
        let char_offset = paragraph.text.get(..byte).ok_or(InvalidRange)?.chars().count();
        let others = paragraph_fields(&paragraph);
        let give = self.reference_target_id(kind, target, false)?;
        // Giving an ID or changing the story writes the section again from the model; it must
        // come back whole.
        for changed in [Some(section), give.map(|(place, _)| place.section())].into_iter().flatten() {
            let original = self.core.document().sections.get(changed).ok_or(InvalidRange)?;
            if !super::preservation::raw_section_is_rewritten(original, &super::preservation::copy_section_model(original)) {
                return Err(UnsupportedContent);
            }
        }
        let wanted = ModifyData::CrossReference { kind, content, target: target.to_owned(), shown: shown.to_owned(), link, open: open.min(2) };
        let command = command(kind, content, target, &format!("{};{};", u8::from(link), open.min(2)));
        let savable: Vec<DocumentFormat> = [DocumentFormat::Hwp, DocumentFormat::Hwpx].into_iter()
            .filter(|format| self.encode(*format).is_ok()).collect();
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| -> Result<usize, EditDocumentError> {
            if let Some((place, id)) = give {
                let mut staged = self.core.document().clone();
                give_id(&mut staged, place, id)?;
                staged.sections.get_mut(place.section()).ok_or(EditFailed)?.raw_stream = None;
                self.core.set_document(staged);
            }
            // As in the body: a 누름틀 goes in, takes the text and becomes the reference.
            let field_id = self.atomic_edit(|core| {
                let reply = core.insert_click_here_field_at_in_cell(section, parent, owner, cell, index, char_offset, text_box, "", "", "", false)
                    .map_err(|_| UnsupportedContent)?;
                let reply: serde_json::Value = serde_json::from_str(&reply).map_err(|_| EditFailed)?;
                let field_id = reply["fieldId"].as_u64().and_then(|id| u32::try_from(id).ok()).ok_or(EditFailed)?;
                if !shown.is_empty() {
                    core.set_field_value_by_id(field_id, shown).map_err(|_| UnsupportedContent)?;
                }
                Ok(field_id)
            })?;
            let mut staged = self.core.document().clone();
            let body = staged.sections.get_mut(section).ok_or(EditFailed)?;
            let holder = paragraph_mut(&mut body.paragraphs, &path, index).ok_or(EditFailed)?;
            let field = holder.controls.iter_mut().find_map(|item| match item {
                Control::Field(field) if field.field_id == field_id => Some(field),
                _ => None,
            }).ok_or(EditFailed)?;
            *field = Field {
                field_type: FieldType::CrossRef,
                ctrl_id: ::rhwp::parser::tags::FIELD_CROSSREF,
                command: command.clone(),
                properties: 0x2,
                field_id: field.field_id,
                // Hangul 2024 writes the field code as the fieldid (12-24).
                instance_id: Some(::rhwp::parser::tags::FIELD_CROSSREF),
                parameters: parameters(kind, content, target, &command, link, open),
                ..Default::default()
            };
            body.raw_stream = None;
            self.core.set_document(staged);
            let check = |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
                let holder = read(candidate).ok_or(EditFailed)?;
                let found = holder.field_ranges.iter().filter(|range| range.start_char_idx == char_offset).any(|range| {
                    let read = match holder.controls.get(range.control_idx) {
                        Some(Control::Field(field)) if field.field_type == FieldType::CrossRef => super::modify_data::parse_reference(&field.command)
                            .map(|read| (read, super::modify_data::reference_linked(&field.command), super::modify_data::reference_open(&field.command))),
                        _ => None,
                    };
                    let text = super::modify_data::field_text(&holder, range.control_idx);
                    read.zip(text).map(|(((target, kind, content), link, open), shown)| ModifyData::CrossReference { kind, content, target, shown, link, open })
                        .as_ref() == Some(&wanted)
                });
                let listed = candidate.names_listed(kind, target);
                let mut fields = paragraph_fields(&holder);
                let new = fields.iter().position(|field| *field == (FieldType::CrossRef, command.clone(), shown.to_owned()));
                let others_kept = new.map(|index| fields.remove(index)).is_some() && fields == others;
                (found && listed && others_kept).then_some(()).ok_or(EditFailed)
            };
            check(self)?;
            for format in &savable {
                let reopened = EngineDocument::open(&self.encode(*format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?;
                // It is read from the same folder as this one.
                reopened.set_reference_folder(self.reference_folder().as_deref());
                check(&reopened)?;
            }
            Ok(byte + shown.len())
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        new_document, open_document, BodyParagraph, CrossReferenceTarget, Document, DocumentEdit, DocumentFormat, EditDocumentError,
        ModifyData, ModifyKind, NewDocument, ReferencePlace, TextPosition, TextRange,
    };

    const HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-cross-reference.hwp");
    const HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-cross-reference.hwpx");
    const NESTED_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-cross-reference-nested.hwp");
    const NESTED_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-cross-reference-nested.hwpx");
    const ADJACENT_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-cross-reference-adjacent.hwp");
    const ADJACENT_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-cross-reference-adjacent.hwpx");
    const STALE_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-cross-reference-stale.hwpx");
    const BOXES_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-cross-reference-boxes.hwp");
    const BOXES_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-cross-reference-boxes.hwpx");
    const CELL_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-cross-reference-cell.hwp");
    const CELL_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-cross-reference-cell.hwpx");
    const IDS_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-cross-reference-ids.hwp");
    const IDS_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-cross-reference-ids.hwpx");
    const IDS_MOVED_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-cross-reference-ids-moved.hwpx");
    const OTHER_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-cross-reference-other.hwp");
    const OTHER_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-cross-reference-other.hwpx");
    const FROM_OTHER_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-cross-reference-from-other.hwpx");

    fn body(paragraph: usize) -> BodyParagraph {
        BodyParagraph { section: 0, paragraph }
    }

    /// The body paragraph whose text starts with `start`.
    fn find(document: &Document, start: &str) -> BodyParagraph {
        (0..).map(body).take_while(|at| document.paragraph_text(*at).is_ok())
            .find(|at| document.paragraph_text(*at).unwrap().starts_with(start))
            .unwrap_or_else(|| panic!("no paragraph {start:?}"))
    }

    /// The reference right after `label` in its paragraph: its control and what it holds.
    fn reference(document: &Document, label: &str) -> (BodyParagraph, usize, Option<ModifyData>) {
        let at = find(document, label);
        let found = document.modify_target(TextPosition { paragraph: at, byte: label.len() }).expect(label);
        assert_eq!(found.kind, ModifyKind::CrossReference, "{label}");
        (at, found.control, document.modify_data(at, found.control))
    }

    /// The references Hangul put in right after a `[`: the paragraph's text before it, where
    /// the reference starts and what it holds.
    fn bracketed(document: &Document) -> Vec<(String, TextPosition, ModifyData)> {
        (0..).map(body).take_while(|at| document.paragraph_text(*at).is_ok()).filter_map(|at| {
            let text = document.paragraph_text(at).unwrap();
            let from = TextPosition { paragraph: at, byte: text.find('[')? + 1 };
            let found = document.modify_target(from).filter(|found| found.kind == ModifyKind::CrossReference)?;
            Some((text[..from.byte - 1].trim().to_owned(), from, document.modify_data(at, found.control)?))
        }).collect()
    }

    fn rows(targets: &[CrossReferenceTarget], kind: u8) -> Vec<(String, String, String)> {
        targets.iter().filter(|item| item.kind == kind).map(|item| (item.label.clone(), item.number.clone(), item.text.clone())).collect()
    }

    fn row(label: &str, number: &str, text: &str) -> (String, String, String) {
        (label.to_owned(), number.to_owned(), text.to_owned())
    }

    /// Hangul 2024's own file (12-15): a 개요 1 heading 첫 제목, a footnote 각주글, an endnote
    /// 미주글, a table captioned 표글 and one without a caption, an equation captioned 수식글, a
    /// picture captioned 그림글, a bookmark 갈피1, and a reference to each that Hangul put in
    /// (표 캡션 내용, 그림 번호, 수식 쪽 번호, 각주 번호, 미주 번호, 개요 내용, 책갈피 위/아래).
    #[test]
    fn targets_and_references_read_as_hangul_lists_and_shows_them_in_both_formats() {
        for (label, bytes) in [("hwp", HWP), ("hwpx", HWPX)] {
            let document = open_document(bytes).unwrap();
            let targets = document.cross_reference_targets();
            assert_eq!(rows(&targets, 0), [row("표 1 표글", "1", "표 1 표글"), row("표 2", "2", "표 2")], "{label}");
            assert_eq!(rows(&targets, 1), [row("그림 1 그림글", "1", "그림 1 그림글")], "{label}");
            assert_eq!(rows(&targets, 2), [row("수식 1 수식글", "1", "수식 1 수식글")], "{label}");
            assert_eq!(rows(&targets, 3), [row("1) 각주글", "1", "각주글")], "{label}");
            assert_eq!(rows(&targets, 4), [row("1) 미주글", "1", "미주글")], "{label}");
            assert_eq!(rows(&targets, 5), [row("1.첫 제목", "1.", "첫 제목")], "{label}");
            assert_eq!(rows(&targets, 6), [row("갈피1", "갈피1", "갈피1")], "{label}");
            let wanted = [
                ("참조표 ", 0, 2, "표 1 표글"), ("참조그림 ", 1, 1, "1"), ("참조수식 ", 2, 0, "1"), ("참조각주 ", 3, 1, "1"),
                ("참조미주 ", 4, 1, "1"), ("참조개요 ", 5, 2, "첫 제목"), ("참조책갈피 ", 6, 3, "위"),
            ];
            for (start, kind, content, shown) in wanted {
                let (_, _, data) = reference(&document, start);
                let Some(ModifyData::CrossReference { kind: got, content: code, target, shown: seen, .. }) = data else { panic!("{label} {start}") };
                assert_eq!((got, code, seen.as_str()), (kind, content, shown), "{label} {start}");
                // The reference names the target as the list does: Hangul's own IDs.
                let named = targets.iter().find(|item| item.kind == kind && item.target == target);
                assert!(named.is_some(), "{label} {start}: {target} not among {targets:?}");
                if kind != 6 {
                    assert!(target.starts_with('#') && target != "#0", "{label} {target}");
                }
            }
            // What each shows is what Jueony works out for it.
            assert!(!document.cross_references_are_stale(), "{label}");
        }
    }

    /// Hangul 2024's own file (12-16): a captioned table whose first cell holds a heading 칸제목,
    /// a bookmark 칸갈피, a footnote 칸각주 and a table captioned 속표글; a 글상자 holding 상자제목,
    /// 상자갈피, 상자각주 and a table captioned 상자표글; a 블록 책갈피 덩이 over 블록 and a
    /// bookmark 갈피1; a table 둘째표글; 새 번호 7 and a table 셋째표글; 새 번호 5 and a footnote
    /// 둘째각주. Hangul put in a reference with every 참조 내용 to each (`T0-0 [1]` …).
    #[test]
    fn targets_in_cells_and_text_boxes_count_on_and_follow_new_numbers_as_hangul_lists_them() {
        for (label, bytes) in [("hwp", NESTED_HWP), ("hwpx", NESTED_HWPX)] {
            let document = open_document(bytes).unwrap();
            let targets = document.cross_reference_targets();
            assert_eq!(rows(&targets, 0), [
                row("표 1 표글", "1", "표 1 표글"), row("표 2 속표글", "2", "표 2 속표글"), row("표 3 상자표글", "3", "표 3 상자표글"),
                row("표 4 둘째표글", "4", "표 4 둘째표글"), row("표 7 셋째표글", "7", "표 7 셋째표글"),
            ], "{label}");
            assert_eq!(rows(&targets, 3), [row("1) 칸각주", "1", "칸각주"), row("2) 상자각주", "2", "상자각주"), row("5) 둘째각주", "5", "둘째각주")], "{label}");
            // The headings of the body, of table cells and of the 글상자, in document order.
            assert_eq!(rows(&targets, 5), [
                row("1.첫 제목", "1.", "첫 제목"), row("2.칸제목", "2.", "칸제목"), row("3.상자제목", "3.", "상자제목"),
            ], "{label}");
            let marks: Vec<(&str, &str, bool)> = targets.iter().filter(|item| item.kind == 6)
                .map(|item| (item.target.as_str(), item.text.as_str(), item.block)).collect();
            assert_eq!(marks, [("칸갈피", "칸갈피", false), ("상자갈피", "상자갈피", false), ("덩이", "블록", true), ("갈피1", "갈피1", false)], "{label}");
            // Every reference names a listed target and shows what Jueony works out for it:
            // the page, the number, the caption or text (`?` for a plain 책갈피's 내용) and 위.
            let mut checked = 0;
            for (name, from, data) in bracketed(&document) {
                let ModifyData::CrossReference { kind, content, target, shown, .. } = data else { unreachable!() };
                assert!(targets.iter().any(|item| item.kind == kind && item.target == target), "{label} {name}: {target}");
                assert_eq!(document.cross_reference_text(from, kind, content, &target), Some(shown), "{label} {name}");
                checked += 1;
            }
            assert_eq!(checked, 5 * 4 + 3 * 3 + 3 * 4 + 4 * 4, "{label}");
            assert!(!document.cross_references_are_stale(), "{label}");
        }
    }

    /// Hangul 2024's own file (12-16): a 개요 1 heading 첫 제목; a table whose first cell holds a
    /// heading 칸제목, a picture captioned 칸그림글, an equation captioned 칸수식글 and an endnote
    /// 칸미주글; a 글상자 holding a heading 상자제목, a 개요 2 heading 상자둘째 and the same
    /// (상자그림글, 상자수식글, 상자미주글); a heading 뒤 제목; and the same in the body
    /// (본문그림글, 본문수식글, 본문미주). Hangul put in a reference with every 참조 내용 to each
    /// (`P0-0 [1]` …): the headings read `1.`, `2.`, `3.`, `가.`, `4.` and the rest count on in
    /// document order.
    #[test]
    fn numbered_targets_in_cells_and_text_boxes_read_as_hangul_numbers_them() {
        for (label, bytes) in [("hwp", BOXES_HWP), ("hwpx", BOXES_HWPX)] {
            let document = open_document(bytes).unwrap();
            let targets = document.cross_reference_targets();
            assert_eq!(rows(&targets, 1), [
                row("그림 1 칸그림글", "1", "그림 1 칸그림글"), row("그림 2 상자그림글", "2", "그림 2 상자그림글"),
                row("그림 3 본문그림글", "3", "그림 3 본문그림글"),
            ], "{label}");
            assert_eq!(rows(&targets, 2), [
                row("수식 1 칸수식글", "1", "수식 1 칸수식글"), row("수식 2 상자수식글", "2", "수식 2 상자수식글"),
                row("수식 3 본문수식글", "3", "수식 3 본문수식글"),
            ], "{label}");
            assert_eq!(rows(&targets, 4), [row("1) 칸미주글", "1", "칸미주글"), row("2) 상자미주글", "2", "상자미주글"), row("3) 본문미주", "3", "본문미주")], "{label}");
            assert_eq!(rows(&targets, 5), [
                row("1.첫 제목", "1.", "첫 제목"), row("2.칸제목", "2.", "칸제목"), row("3.상자제목", "3.", "상자제목"),
                row("가.상자둘째", "가.", "상자둘째"), row("4.뒤 제목", "4.", "뒤 제목"),
            ], "{label}");
            let mut checked = 0;
            for (name, from, data) in bracketed(&document) {
                let ModifyData::CrossReference { kind, content, target, shown, .. } = data else { unreachable!() };
                assert!(targets.iter().any(|item| item.kind == kind && item.target == target), "{label} {name}: {target}");
                // The body's last paragraph (its picture, equation and endnote) starts page 2,
                // as Hangul lays it out: `P2-0 [2]`.
                assert_eq!(document.cross_reference_text(from, kind, content, &target), Some(shown), "{label} {name}");
                checked += 1;
            }
            assert_eq!(checked, 3 * 4 + 3 * 4 + 3 * 2 + 5 * 4, "{label}");
            let pages: Vec<u32> = targets.iter().filter(|item| matches!(item.kind, 1 | 2 | 4)).map(|item| item.page).collect();
            assert_eq!(pages, [1, 1, 2, 1, 1, 2, 1, 1, 2], "{label}");
            assert!(!document.cross_references_are_stale(), "{label}");
        }
    }

    /// With the caret in a table cell or a 글상자, a reference goes in as in the body and comes
    /// back from saving; a refresh makes one that shows what its target no longer is follow it,
    /// in its cell or 글상자, and so does opening the file again.
    #[test]
    fn a_reference_goes_in_and_follows_its_target_in_a_cell_and_a_text_box() {
        use crate::{BodyObjectAddress, CellParagraph, StoryParagraph, TableAddress};
        use ::rhwp::model::control::Control;
        for (bytes, format) in [(BOXES_HWPX, DocumentFormat::Hwpx), (BOXES_HWP, DocumentFormat::Hwp)] {
            // As a file Jueony wrote, which it can write again in that format.
            let mut document = open_document(&open_document(bytes).unwrap().encode(format).unwrap()).unwrap();
            document.refresh_cross_references();
            assert!(!document.cross_references_are_stale(), "{format:?}");
            // The first cell's and the 글상자's last paragraph, at its end.
            let (mut cell, mut boxed) = (None, None);
            for (index, paragraph) in document.inner.core.document().sections[0].paragraphs.iter().enumerate() {
                for (control, item) in paragraph.controls.iter().enumerate() {
                    match item {
                        Control::Table(table) if cell.is_none() => {
                            let last = table.cells[0].paragraphs.len() - 1;
                            let story = CellParagraph { table: TableAddress { anchor: body(index), control }, row: 0, column: 0, paragraph: last };
                            cell = Some((StoryParagraph::Cell(story), table.cells[0].paragraphs[last].text.len()));
                        }
                        Control::Shape(shape) if boxed.is_none() => {
                            let Some(text_box) = shape.drawing().and_then(|drawing| drawing.text_box.as_ref()) else { continue };
                            let last = text_box.paragraphs.len() - 1;
                            let owner = BodyObjectAddress { anchor: body(index), control };
                            boxed = Some((StoryParagraph::TextBox { owner, paragraph: last }, text_box.paragraphs[last].text.len()));
                        }
                        _ => {}
                    }
                }
            }
            let ((cell, in_cell), (boxed, in_box)) = (cell.unwrap(), boxed.unwrap());
            let targets = document.cross_reference_targets();
            let named = |label: &str| targets.iter().find(|item| item.label == label).unwrap_or_else(|| panic!("{label}")).target.clone();
            let (first, after) = (named("1.첫 제목"), named("4.뒤 제목"));
            assert_eq!(document.insert_story_cross_reference(cell, in_cell, 5, 1, &first, "1.", false, 0), Ok(in_cell + 2), "{format:?}");
            // Text that is not what the heading says: the next refresh writes the heading.
            assert_eq!(document.insert_story_cross_reference(boxed, in_box, 5, 2, &after, "옛 글", false, 0), Ok(in_box + "옛 글".len()), "{format:?}");
            // A plain 책갈피 has no 책갈피 내용, nor does a 머리말 take one here.
            assert_eq!(document.insert_story_cross_reference(cell, 0, 6, 2, "없음", "?", false, 0), Err(EditDocumentError::InvalidRange));
            let nested = |document: &Document| -> Vec<ModifyData> {
                document.inner.references().into_iter().filter(|found| !found.path.is_empty()).map(|found| found.data).collect()
            };
            let reference = |target: &str, content, shown: &str| ModifyData::CrossReference { kind: 5, content, target: target.into(), shown: shown.into(), link: false, open: 0 };
            assert_eq!(nested(&document), [reference(&first, 1, "1."), reference(&after, 2, "옛 글")], "{format:?}");
            assert!(document.cross_references_are_stale(), "{format:?}");
            // Saved as it is, the file shows the old text until it is opened again.
            let stale = document.encode(format).unwrap();
            let changes = document.refresh_cross_references();
            assert_eq!(changes.iter().map(|change| (change.1, change.2)).collect::<Vec<_>>(), [(0, 0)], "{format:?}");
            assert!(!document.cross_references_are_stale(), "{format:?}");
            let wanted = [reference(&first, 1, "1."), reference(&after, 2, "뒤 제목")];
            assert_eq!(nested(&document), wanted, "{format:?}");
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(nested(&reopened), wanted, "{format:?}");
            assert!(!reopened.cross_references_are_stale(), "{format:?}");
            let mut opened = open_document(&stale).unwrap();
            assert!(opened.cross_references_are_stale(), "{format:?}");
            opened.refresh_cross_references();
            assert_eq!(nested(&opened), wanted, "{format:?}");
        }
    }

    /// Hangul 2024's own file (12-16): bookmarks 갈피0 at the end of body paragraph 0 and 갈피1 at
    /// the end of paragraph 1, then a table whose cell holds `칸 [갈피0] [갈피1] [칸갈피]` and `둘
    /// [갈피0] [갈피1] 끝` with the bookmark 칸갈피 at its end, then `뒤 [칸갈피] [갈피1]`, each a
    /// 위/아래 reference. Hangul shows 아래 아래 아래, 위 아래 and 위 위: between the cell's
    /// paragraphs and the body's it compares the paragraphs' numbers in their own lists alone.
    #[test]
    fn up_or_down_between_a_cell_and_the_body_reads_as_hangul_shows_it() {
        for (label, bytes) in [("hwp", CELL_HWP), ("hwpx", CELL_HWPX)] {
            let document = open_document(bytes).unwrap();
            let found: Vec<(bool, String)> = document.inner.references().into_iter().map(|found| {
                let ModifyData::CrossReference { shown, .. } = found.data else { unreachable!() };
                (found.path.is_empty(), shown)
            }).collect();
            let row = |body: bool, shown: &str| (body, shown.to_owned());
            assert_eq!(found, [
                row(false, "아래"), row(false, "아래"), row(false, "아래"), row(false, "위"), row(false, "아래"), row(true, "위"), row(true, "위"),
            ], "{label}");
            assert!(!document.cross_references_are_stale(), "{label}");
        }
    }

    /// A reference to a heading in a 글상자 goes in and survives saving; the heading takes the
    /// ID it is given where the walk met it, inside the text box.
    #[test]
    fn a_reference_goes_in_to_a_heading_in_a_text_box() {
        for (bytes, format) in [(BOXES_HWP, DocumentFormat::Hwp), (BOXES_HWPX, DocumentFormat::Hwpx)] {
            let mut document = open_document(bytes).unwrap();
            let end = find(&document, "끝 문단");
            let start = "끝 문단".len();
            let targets = document.cross_reference_targets();
            let named = |label: &str| targets.iter().find(|item| item.label == label).unwrap_or_else(|| panic!("{label}")).target.clone();
            let (box_heading, second) = (named("3.상자제목"), named("가.상자둘째"));
            let at = TextPosition { paragraph: end, byte: start };
            assert_eq!(document.cross_reference_text(at, 5, 2, &second).as_deref(), Some("상자둘째"));
            document.insert_cross_reference(at, 5, 2, &second, "상자둘째", false, 0).unwrap();
            document.insert_cross_reference(at, 5, 1, &box_heading, "3.", false, 0).unwrap();
            let text = "끝 문단3.상자둘째";
            assert_eq!(document.paragraph_text(end).unwrap(), text);
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.paragraph_text(end).unwrap(), text, "{format:?}");
            let listed = reopened.cross_reference_targets();
            // Inside each: after `3`, after `상`.
            for (byte, target) in [(start + 1, &box_heading), (start + "3.상".len(), &second)] {
                let found = reopened.modify_target(TextPosition { paragraph: end, byte }).unwrap();
                let Some(ModifyData::CrossReference { target: named, .. }) = reopened.modify_data(end, found.control) else { panic!("{byte}") };
                assert_eq!(&named, target, "{format:?}");
                assert!(listed.iter().any(|item| item.kind == 5 && item.target == *target), "{format:?}");
            }
            let at = TextPosition { paragraph: end, byte: start };
            assert_eq!(reopened.cross_reference_text(at, 5, 1, &box_heading).as_deref(), Some("3."), "{format:?}");
        }
        // Without an ID, the text box's heading takes the one it is given.
        let document = open_document(BOXES_HWPX).unwrap();
        let listed = document.inner.listed();
        let place = listed.iter().find(|entry| entry.target.label == "3.상자제목").and_then(|entry| entry.place).unwrap();
        assert!(matches!(place, super::Place::Nested { .. }), "{place:?}");
        let mut model = document.inner.core.document().clone();
        super::give_id(&mut model, place, 4243).unwrap();
        let mut found = Vec::new();
        for section in &model.sections {
            super::walk(&section.paragraphs, &mut Vec::new(), &mut |_, _, paragraph, control| {
                if control.is_none() && super::paragraph_id(paragraph) == 4243 {
                    found.push(paragraph.text.clone());
                }
            });
        }
        assert_eq!(found, ["상자제목"]);
    }

    /// A reference to a table in a cell, to a heading in a cell and to a 블록 책갈피's text goes
    /// in and survives saving; 책갈피 내용 is refused for a plain 책갈피, in 넣기 and in 고치기.
    #[test]
    fn a_reference_goes_in_to_a_target_in_a_cell_and_to_a_block_bookmark_s_text() {
        let mut document = open_document(NESTED_HWPX).unwrap();
        let end = find(&document, "끝 문단");
        let start = "끝 문단".len();
        let targets = document.cross_reference_targets();
        let named = |label: &str| targets.iter().find(|item| item.label == label).unwrap_or_else(|| panic!("{label}")).target.clone();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: end, bytes: start..start }, replacement: "abc" }).unwrap();
        // From the last letter back, so the places before it stay.
        let wanted = [
            (3, ModifyData::CrossReference { kind: 6, content: 2, target: "덩이".into(), shown: "블록".into(), link: false, open: 0 }),
            (2, ModifyData::CrossReference { kind: 5, content: 1, target: named("2.칸제목"), shown: "2.".into(), link: false, open: 0 }),
            (1, ModifyData::CrossReference { kind: 0, content: 2, target: named("표 2 속표글"), shown: "표 2 속표글".into(), link: false, open: 0 }),
        ];
        for (offset, data) in &wanted {
            let ModifyData::CrossReference { kind, content, target, shown, .. } = data else { unreachable!() };
            let at = TextPosition { paragraph: end, byte: start + offset };
            assert_eq!(document.cross_reference_text(at, *kind, *content, target).as_ref(), Some(shown));
            document.insert_cross_reference(at, *kind, *content, target, shown, false, 0).unwrap();
        }
        let text = "끝 문단a표 2 속표글b2.c블록";
        assert_eq!(document.paragraph_text(end).unwrap(), text);
        let at = TextPosition { paragraph: end, byte: start };
        assert_eq!(document.insert_cross_reference(at, 6, 2, "갈피1", "?", false, 0), Err(EditDocumentError::InvalidRange));
        let first = document.modify_target(TextPosition { paragraph: end, byte: start + 1 }).unwrap();
        let plain = ModifyData::CrossReference { kind: 6, content: 2, target: "갈피1".into(), shown: "?".into(), link: false, open: 0 };
        assert_eq!(document.set_modify_data(end, first.control, &plain), Err(EditDocumentError::InvalidRange));
        assert_eq!(document.paragraph_text(end).unwrap(), text);
        assert!(!document.cross_references_are_stale());
        let reopened = open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        assert_eq!(reopened.paragraph_text(end).unwrap(), text);
        let listed = reopened.cross_reference_targets();
        for ((_, data), letter) in wanted.iter().zip(["c", "b", "a"]) {
            let at = TextPosition { paragraph: end, byte: text.find(letter).unwrap() + 1 };
            let found = reopened.modify_target(at).unwrap();
            assert_eq!(reopened.modify_data(end, found.control).as_ref(), Some(data), "{letter}");
            let ModifyData::CrossReference { kind, target, .. } = data else { unreachable!() };
            assert!(listed.iter().any(|item| item.kind == *kind && item.target == *target), "{letter}");
        }
        assert!(!reopened.cross_references_are_stale());
    }

    /// A target in a cell without an ID gets one where the walk met it, and nothing else does.
    #[test]
    fn a_target_in_a_cell_takes_the_id_it_is_given() {
        use ::rhwp::model::control::Control;
        let document = open_document(NESTED_HWPX).unwrap();
        let listed = document.inner.listed();
        let place = |label: &str| listed.iter().find(|entry| entry.target.label == label).and_then(|entry| entry.place).unwrap();
        let (table, heading) = (place("표 2 속표글"), place("2.칸제목"));
        assert!(matches!(table, super::Place::Nested { .. }) && matches!(heading, super::Place::Nested { .. }), "{table:?} {heading:?}");
        let mut model = document.inner.core.document().clone();
        super::give_id(&mut model, table, 4242).unwrap();
        super::give_id(&mut model, heading, 777).unwrap();
        let (mut tables, mut headings) = (Vec::new(), Vec::new());
        for section in &model.sections {
            super::walk(&section.paragraphs, &mut Vec::new(), &mut |path, _, paragraph, control| match control {
                Some(control) => {
                    if let Control::Table(table) = &paragraph.controls[control] {
                        tables.push(table.common.instance_id);
                    }
                }
                None if !path.is_empty() && paragraph.text.contains("칸제목") => headings.push(super::paragraph_id(paragraph)),
                None => {}
            });
        }
        assert_eq!(tables.len(), 5);
        assert_eq!((tables[1], tables.iter().filter(|id| **id == 4242).count()), (4242, 1));
        assert_eq!(headings, [777]);
    }

    /// The shown text follows the target (Hangul 2024, 12-16): a file whose heading was changed
    /// outside Hangul, a heading that gets more text and another heading before it, and 새 번호
    /// before a table.
    #[test]
    fn references_show_what_their_targets_are_after_a_refresh() {
        // Hangul's file; its heading 첫 제목 was then made 바꾼 첫 제목 in the XML.
        let mut stale = open_document(STALE_HWPX).unwrap();
        let at = find(&stale, "RO2 [");
        assert_eq!(stale.paragraph_text(at).unwrap(), "RO2 [첫 제목]");
        assert!(stale.cross_references_are_stale());
        let start = TextPosition { paragraph: at, byte: "RO2 [".len() };
        assert_eq!(stale.refresh_cross_references(), [(start, "첫 제목".len(), "바꾼 첫 제목".len())]);
        assert_eq!(stale.paragraph_text(at).unwrap(), "RO2 [바꾼 첫 제목]");
        assert!(!stale.cross_references_are_stale());
        assert_eq!(stale.refresh_cross_references(), []);
        let reopened = open_document(&stale.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        assert_eq!(reopened.paragraph_text(at).unwrap(), "RO2 [바꾼 첫 제목]");
        assert!(!reopened.cross_references_are_stale());

        // A document Jueony made: 앞, a heading 제목 and references to its number and its text.
        let mut made = new_document(NewDocument::default()).unwrap();
        made.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(0), bytes: 0..0 }, replacement: "앞제목 번호 내용" }).unwrap();
        for split in ["앞제목 번호", "앞제목", "앞"] {
            made.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph: body(0), byte: split.len() } }).unwrap();
        }
        made.set_body_paragraph_outline(body(1), Some(0)).unwrap();
        let heading = made.cross_reference_targets().into_iter().find(|item| item.kind == 5).unwrap();
        made.insert_cross_reference(TextPosition { paragraph: body(2), byte: 1 }, 5, 1, &heading.target, "1.", false, 0).unwrap();
        made.insert_cross_reference(TextPosition { paragraph: body(3), byte: 1 }, 5, 2, &heading.target, "제목", false, 0).unwrap();
        assert!(!made.cross_references_are_stale());
        made.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(1), bytes: 0..0 }, replacement: "새 " }).unwrap();
        made.set_body_paragraph_outline(body(0), Some(0)).unwrap();
        assert!(made.cross_references_are_stale());
        assert_eq!(made.refresh_cross_references().len(), 2);
        assert_eq!((made.paragraph_text(body(2)).unwrap(), made.paragraph_text(body(3)).unwrap()), (" 2.번호", " 새 제목내용"));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&made.encode(format).unwrap()).unwrap();
            assert_eq!((reopened.paragraph_text(body(2)).unwrap(), reopened.paragraph_text(body(3)).unwrap()), (" 2.번호", " 새 제목내용"), "{format:?}");
            assert!(!reopened.cross_references_are_stale(), "{format:?}");
        }

        // 새 번호 7 in front of Hangul's first table: its number and caption follow.
        let mut document = open_document(HWPX).unwrap();
        let table = find(&document, "표 ");
        document.apply(DocumentEdit::InsertNewNumber { at: TextPosition { paragraph: table, byte: 0 }, kind: 4, start: 7 }).unwrap();
        assert_eq!(rows(&document.cross_reference_targets(), 0), [row("표 7 표글", "7", "표 7 표글"), row("표 8", "8", "표 8")]);
        assert_eq!(document.refresh_cross_references().len(), 1);
        let reference = find(&document, "참조표 ");
        assert_eq!(document.paragraph_text(reference).unwrap(), "참조표 표 7 표글 끝");
    }

    /// Hangul 2024 keeps references side by side and one put in before another (12-16, fixture
    /// `hangul-cross-reference-adjacent`: `AD [표 1 표글갈피13]`, `BF [1] 가운데 갈피1 끝` and a
    /// footnote). Jueony puts one in right before a field, right after it, at the start of its
    /// paragraph and after a footnote at the paragraph's end; the fields and the footnote stay
    /// what and where they were through saving.
    #[test]
    fn a_reference_goes_in_beside_another_field_and_around_a_footnote() {
        for (label, bytes, format) in [
            ("hwp", HWP, DocumentFormat::Hwp), ("hwpx", HWPX, DocumentFormat::Hwpx),
            ("adjacent hwp", ADJACENT_HWP, DocumentFormat::Hwp), ("adjacent hwpx", ADJACENT_HWPX, DocumentFormat::Hwpx),
        ] {
            // As a file Jueony wrote, which it can write again in that format.
            let saved = open_document(bytes).unwrap().encode(format).unwrap();
            let original = open_document(&saved).unwrap();
            let table = original.cross_reference_targets().into_iter().find(|item| item.kind == 0).unwrap();
            let notes = |document: &Document| document.cross_reference_targets().into_iter().filter(|item| item.kind == 3)
                .map(|item| (item.label, item.at.paragraph)).collect::<Vec<_>>();
            for start in ["참조표 ", "참조각주 ", "각주 ", "AD [", "BF ["] {
                let Some(at) = (0..).map(body).take_while(|at| original.paragraph_text(*at).is_ok())
                    .find(|at| original.paragraph_text(*at).unwrap().starts_with(start)) else { continue };
                let text = original.paragraph_text(at).unwrap().to_owned();
                // The start, right before what follows the label, the end, and right after each field.
                let mut places = vec![0, start.len(), text.len()];
                let fields: Vec<(usize, ModifyData)> = (0..=text.len()).filter(|byte| text.is_char_boundary(*byte)).filter_map(|byte| {
                    let found = original.modify_target(TextPosition { paragraph: at, byte })?;
                    (found.kind == ModifyKind::CrossReference && found.at.byte == byte).then(|| (byte, original.modify_data(at, found.control).unwrap()))
                }).collect();
                for (byte, data) in &fields {
                    let ModifyData::CrossReference { shown, .. } = data else { unreachable!() };
                    places.extend([*byte, byte + shown.len()]);
                }
                places.sort_unstable();
                places.dedup();
                for byte in places {
                    let mut document = open_document(&saved).unwrap();
                    let put = TextPosition { paragraph: at, byte };
                    let result = document.insert_cross_reference(put, 0, 1, &table.target, "N", false, 0);
                    assert_eq!(result, Ok(TextPosition { paragraph: at, byte: byte + 1 }), "{label} {text:?} at {byte}");
                    let wanted = format!("{}N{}", &text[..byte], &text[byte..]);
                    let reopened = open_document(&document.encode(format).unwrap()).unwrap();
                    for read in [&document, &reopened] {
                        assert_eq!(read.paragraph_text(at).unwrap(), wanted, "{label} at {byte}");
                        let new = ModifyData::CrossReference { kind: 0, content: 1, target: table.target.clone(), shown: "N".into(), link: false, open: 0 };
                        assert!((0..32).any(|control| read.modify_data(at, control).as_ref() == Some(&new)), "{label} {text:?} at {byte}");
                        // The fields that were there hold what they held, one byte on when after it.
                        for (was, data) in &fields {
                            let now = if *was >= byte { was + 1 } else { *was };
                            let found = read.modify_target(TextPosition { paragraph: at, byte: now }).unwrap();
                            assert_eq!(read.modify_data(at, found.control).as_ref(), Some(data), "{label} {text:?} at {byte}: the field at {was}");
                        }
                        assert_eq!(notes(read), notes(&original), "{label} {text:?} at {byte}");
                    }
                }
            }
        }
    }

    /// A reference between two others follows its target without touching its neighbours.
    #[test]
    fn a_refresh_changes_a_reference_between_two_others_alone() {
        let mut document = open_document(ADJACENT_HWPX).unwrap();
        let at = find(&document, "AD [");
        assert_eq!(document.paragraph_text(at).unwrap(), "AD [표 1 표글갈피13]");
        let middle = TextPosition { paragraph: at, byte: "AD [표 1 표글".len() };
        let found = document.modify_target(middle).unwrap();
        let Some(ModifyData::CrossReference { kind, target, .. }) = document.modify_data(at, found.control) else { panic!() };
        let longer = ModifyData::CrossReference { kind, content: 0, target, shown: "12".into(), link: false, open: 0 };
        assert!(document.set_modify_data(at, found.control, &longer).unwrap());
        assert_eq!(document.paragraph_text(at).unwrap(), "AD [표 1 표글123]");
        let reopened = open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        for read in [&document, &reopened] {
            let shown: Vec<String> = ["AD [", "AD [표 1 표글", "AD [표 1 표글12"].iter().map(|before| {
                let found = read.modify_target(TextPosition { paragraph: at, byte: before.len() }).unwrap();
                let Some(ModifyData::CrossReference { shown, .. }) = read.modify_data(at, found.control) else { panic!("{before}") };
                shown
            }).collect();
            assert_eq!(shown, ["표 1 표글", "12", "3"]);
        }
        // What Hangul stored is what Jueony works out, so opening changes nothing.
        for bytes in [ADJACENT_HWP, ADJACENT_HWPX] {
            assert!(!open_document(bytes).unwrap().cross_references_are_stale());
        }
    }

    fn section_xml(bytes: &[u8]) -> String {
        ::rhwp::parser::hwpx::reader::HwpxReader::open(bytes).unwrap().read_file("Contents/section0.xml").unwrap()
    }

    /// 하이퍼링크로 연결 (Hangul 2024, 12-17: `InsertCrossReference` with `?갈피1;6;1;1;0;` saved
    /// that command, `RefHyperLink` true and `RefOpenType` HWPHYPERLINK_JUMP_CURRENTTAB): the
    /// reference keeps it through both formats and 고치기, and leads to its target.
    #[test]
    fn a_reference_linked_to_its_target_is_written_as_hangul_writes_it_and_leads_there() {
        for (label, bytes) in [("hwp", HWP), ("hwpx", HWPX)] {
            let mut document = open_document(bytes).unwrap();
            let at = find(&document, "참조책갈피 ");
            let put = TextPosition { paragraph: at, byte: 0 };
            assert_eq!(document.insert_cross_reference(put, 6, 1, "갈피1", "갈피1", true, 0), Ok(TextPosition { paragraph: at, byte: 7 }), "{label}");
            let mark = document.cross_reference_targets().into_iter().find(|item| item.kind == 6 && item.target == "갈피1").unwrap().at;
            assert_eq!(document.linked_cross_reference_at(TextPosition { paragraph: at, byte: 3 }), Some((0..7, ReferencePlace::Here(mark))), "{label}");
            // Hangul's own reference in the paragraph has no link.
            let plain = "갈피1참조책갈피 ".len();
            assert_eq!(document.linked_cross_reference_at(TextPosition { paragraph: at, byte: plain }), None, "{label}");
            let found = document.modify_target(TextPosition { paragraph: at, byte: 0 }).unwrap();
            let linked = ModifyData::CrossReference { kind: 6, content: 1, target: "갈피1".into(), shown: "갈피1".into(), link: true, open: 0 };
            // Saved in every format the document can be saved in (Hangul's HWPX goes back to HWPX).
            let formats: Vec<DocumentFormat> = [DocumentFormat::Hwp, DocumentFormat::Hwpx].into_iter().filter(|format| document.encode(*format).is_ok()).collect();
            assert!(formats.contains(&DocumentFormat::Hwpx) || label == "hwp", "{label}");
            for format in formats.iter().copied() {
                let again = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(again.modify_data(at, found.control), Some(linked.clone()), "{label} {format:?}");
            }
            // HWP keeps the command alone; HWPX names it in its parameters as Hangul does.
            if formats.contains(&DocumentFormat::Hwpx) {
                let xml = section_xml(&document.encode(DocumentFormat::Hwpx).unwrap());
                assert!(xml.contains(r#"<hp:stringParam name="Command">?갈피1;6;1;1;0;</hp:stringParam>"#), "{label}");
                assert!(xml.contains(r#"<hp:booleanParam name="RefHyperLink">true</hp:booleanParam>"#), "{label}");
            }
            // 고치기 takes the link away and keeps the rest of the command.
            let unlinked = ModifyData::CrossReference { kind: 6, content: 1, target: "갈피1".into(), shown: "갈피1".into(), link: false, open: 0 };
            assert_eq!(document.set_modify_data(at, found.control, &unlinked), Ok(true), "{label}");
            assert_eq!(document.modify_data(at, found.control), Some(unlinked.clone()), "{label}");
            assert_eq!(document.linked_cross_reference_at(TextPosition { paragraph: at, byte: 3 }), None, "{label}");
            for format in formats.iter().copied() {
                let again = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(again.modify_data(at, found.control), Some(unlinked.clone()), "{label} {format:?}");
            }
            if formats.contains(&DocumentFormat::Hwpx) {
                let xml = section_xml(&document.encode(DocumentFormat::Hwpx).unwrap());
                assert!(xml.contains(r#"<hp:stringParam name="Command">?갈피1;6;1;0;0;</hp:stringParam>"#), "{label}");
                assert!(!xml.contains(r#"<hp:booleanParam name="RefHyperLink">true</hp:booleanParam>"#), "{label}");
            }
        }
    }

    /// The headings' targets, as `(target, text)`.
    fn headings(document: &Document) -> Vec<(String, String)> {
        document.cross_reference_targets().into_iter().filter(|item| item.kind == 5).map(|item| (item.target, item.text)).collect()
    }

    /// Hangul 2024's paragraph IDs (12-18, a private COM instance): a paragraph made a 개요
    /// heading by its style, by Enter after a heading, or again after it was made 바탕글 takes a
    /// new ID below 0x80000000 (201648473, 201648474, 201648476 …); a heading made 바탕글 keeps
    /// its ID with the top bit set (2349132123). A reference names the ID itself: the same ID
    /// with the top bit set shows `?`. Its file then had five headings and ten references, each
    /// heading's by its ID (showing its text) and by the other form (`?`).
    ///
    /// The same file changed outside Hangul and opened in it: a heading with Jueony's ID
    /// 268435457 kept it and its reference showed the heading; a heading with the top bit set
    /// and one with ID 0 got new IDs, so the references to the ID they had showed `?`; a 바탕글
    /// paragraph that kept its heading ID was still found (`보통둘`).
    #[test]
    fn heading_ids_are_hangul_s_and_references_show_what_hangul_shows() {
        for (label, bytes) in [("hwp", IDS_HWP), ("hwpx", IDS_HWPX)] {
            let document = open_document(bytes).unwrap();
            let ids: Vec<String> = headings(&document).into_iter().map(|(target, _)| target).collect();
            assert_eq!(ids, ["#201648478", "#201648473", "#201648474", "#201648476", "#201648477"], "{label}");
            assert!(!document.cross_references_are_stale(), "{label}: Jueony shows what Hangul showed");
        }
        let mut document = open_document(IDS_MOVED_HWPX).unwrap();
        let found = headings(&document);
        assert_eq!(found[1], ("#268435457".to_owned(), "개요글".to_owned()));
        // The former heading's ID and ID 0 are no IDs Hangul keeps: each is named by the one it
        // gets when a reference to it goes in.
        let given: Vec<u32> = [2, 3].map(|row| found[row].0[1..].parse().unwrap()).to_vec();
        assert!(given.iter().all(|id| (super::FIRST_GIVEN_ID..0x8000_0000).contains(id)), "{given:?}");
        assert!(document.cross_references_are_stale());
        document.refresh_cross_references();
        let shown = document.paragraph_text(body(5)).unwrap().to_owned();
        assert_eq!(shown, "참조 바탕 / ? / 개요글 / ? / ? / ? / ? / ? / 보통둘 / ? / 끝", "as Hangul showed it after opening the file");
        // A reference to the former heading gives it its new ID, which both formats keep.
        let end = TextPosition { paragraph: body(5), byte: shown.len() };
        let target = found[2].0.clone();
        document.insert_cross_reference(end, 5, 2, &target, "둘째", false, 0).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let Ok(bytes) = document.encode(format) else { continue };
            let again = open_document(&bytes).unwrap();
            assert_eq!(headings(&again)[2], (target.clone(), "둘째".to_owned()), "{format:?}");
            assert!(!again.cross_references_are_stale(), "{format:?}");
            assert!(again.paragraph_text(body(5)).unwrap().ends_with("끝둘째"), "{format:?}");
        }
    }

    /// Command and `RefPath` of a reference to another document as Hangul 2024 writes them
    /// (12-17): the path with `\` before its `:`, `?` and the target.
    #[test]
    fn a_target_in_another_document_is_written_with_its_path() {
        let target = "C:\\자료\\other.hwp?갈피1";
        assert_eq!(super::command(6, 1, target, "0;0;"), "C\\:\\자료\\other.hwp?갈피1;6;1;0;0;");
        assert_eq!(super::named_values(5, 2, "C:\\a.hwpx?#7", "c")[1], ("RefPath", "C\\:\\a.hwpx?#7;".to_owned()));
        assert_eq!(super::super::modify_data::parse_reference("C\\:\\자료\\other.hwp?갈피1;6;1;0;0;"), Some((target.to_owned(), 6, 1)));
        assert_eq!(super::super::modify_data::parse_reference("?갈피1;6;1;0;0;"), Some(("갈피1".to_owned(), 6, 1)));
        assert!(super::valid(6, 1, target, "갈피1") && super::valid(5, 2, "C:\\a.hwpx?#7", "글"));
        assert!(!super::valid(6, 1, "?갈피1", "갈피1") && !super::valid(6, 1, "C:\\a;b.hwp?갈피1", "갈피1") && !super::valid(5, 2, "C:\\a.hwpx?갈피1", "글"));
    }

    /// 상호 참조 to another document (Hangul 2024, 12-17/12-18: its 파일 picks the file; the
    /// reference showed the other file's page 1 and 2 of 갈피1 and 갈피2, the name, 위, the
    /// heading's page, `1.` and `개요글`; opening the document again after the heading was
    /// changed in the other file showed the new heading, and after the file was gone every such
    /// reference showed `?`, as one naming a bookmark the file has not or a path without its
    /// folder did).
    #[test]
    fn a_reference_to_another_document_reads_that_file_as_hangul_does() {
        let folder = std::env::temp_dir().join(format!("jueony-other-reference-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for (name, other) in [("other.hwpx", OTHER_HWPX), ("other.hwp", OTHER_HWP)] {
            let file = folder.join(name);
            std::fs::write(&file, other).unwrap();
            let path = file.to_str().unwrap().to_owned();
            let offered: Vec<(u8, String, String, String, u32)> = open_document(other).unwrap().file_cross_reference_targets().into_iter()
                .map(|item| (item.kind, item.target, item.number, item.text, item.page)).collect();
            assert_eq!(offered, [
                (5, "#201650243".to_owned(), "1.".to_owned(), "개요글".to_owned(), 1),
                (6, "갈피1".to_owned(), "갈피1".to_owned(), "갈피1".to_owned(), 1),
                (6, "갈피2".to_owned(), "갈피2".to_owned(), "갈피2".to_owned(), 2),
            ], "{name}");
            let named = |target: &str| format!("{path}?{target}");
            // A new document takes one too, at the end of its text.
            let mut made = new_document(NewDocument::default()).unwrap();
            made.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(0), bytes: 0..0 }, replacement: "앞 문단 " }).unwrap();
            let end = TextPosition { paragraph: body(0), byte: "앞 문단 ".len() };
            assert_eq!(made.insert_cross_reference(end, 6, 0, &named("갈피2"), "2", true, 0).map(|caret| caret.byte), Ok("앞 문단 2".len()), "{name}");
            let mut document = open_document(HWPX).unwrap();
            let at = find(&document, "참조책갈피 ");
            let start = TextPosition { paragraph: at, byte: 0 };
            for (kind, content, target) in [(5, 1, "#201650243"), (5, 2, "#201650243"), (6, 3, "갈피1"), (6, 0, "갈피2")] {
                let shown = document.cross_reference_text(start, kind, content, &named(target)).unwrap();
                document.insert_cross_reference(start, kind, content, &named(target), &shown, false, 0).unwrap();
            }
            assert!(document.paragraph_text(at).unwrap().starts_with("2위개요글1.참조책갈피"), "{name}");
            assert!(!document.cross_references_are_stale(), "{name}");
            for refused in [named("갈피없음"), "other.hwpx?갈피1".to_owned()] {
                assert_eq!(document.insert_cross_reference(start, 6, 1, &refused, "갈피1", false, 0), Err(EditDocumentError::InvalidRange), "{refused}");
            }
            // Ctrl+클릭 on a linked one leads into the other file.
            document.insert_cross_reference(start, 6, 1, &named("갈피2"), "갈피2", true, 0).unwrap();
            let mark = open_document(other).unwrap().cross_reference_targets().into_iter().find(|item| item.target == "갈피2").unwrap().at;
            assert_eq!(document.linked_cross_reference_at(TextPosition { paragraph: at, byte: 1 }),
                Some((0.."갈피2".len(), ReferencePlace::OtherDocument { path: path.clone(), at: Some(mark), open: 0 })), "{name}");
            let control = document.modify_target(start).unwrap().control;
            let linked = ModifyData::CrossReference { kind: 6, content: 1, target: named("갈피2"), shown: "갈피2".into(), link: true, open: 0 };
            assert_eq!(document.modify_data(at, control), Some(linked.clone()), "{name}");
            let escaped = path.replace(':', "\\:");
            let xml = section_xml(&document.encode(DocumentFormat::Hwpx).unwrap());
            assert!(xml.contains(&format!(r#"<hp:stringParam name="Command">{escaped}?갈피2;6;0;0;0;</hp:stringParam>"#)), "{name}");
            assert!(xml.contains(&format!(r#"<hp:stringParam name="RefPath">{escaped}?#201650243;</hp:stringParam>"#)), "{name}");
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let Ok(bytes) = document.encode(format) else { continue };
                let again = open_document(&bytes).unwrap();
                assert_eq!(again.modify_data(at, control), Some(linked.clone()), "{name} {format:?}");
                assert!(!again.cross_references_are_stale(), "{name} {format:?}");
            }
            // 고치기 to a target here and back.
            let here = ModifyData::CrossReference { kind: 6, content: 1, target: "갈피1".into(), shown: "갈피1".into(), link: true, open: 0 };
            assert_eq!(document.set_modify_data(at, control, &here), Ok(true), "{name}");
            assert_eq!(document.set_modify_data(at, control, &linked), Ok(true), "{name}");
            // The file gone: they show `?`.
            std::fs::remove_file(&file).unwrap();
            assert!(document.cross_references_are_stale(), "{name}");
            document.refresh_cross_references();
            assert!(document.paragraph_text(at).unwrap().starts_with("?????참조책갈피"), "{name}");
        }
        let _ = std::fs::remove_dir(&folder);
    }

    /// Paths from the document's folder and 연결 문서 열기 as Hangul 2024 kept them (12-18, a
    /// private instance; the document saved beside `other.hwpx` and `sub\other.hwpx`): `.\`,
    /// `..\폴더\` and `./sub/` read from the document's folder when it was saved, `sub\…`
    /// without a leading `.` showed `?`; the command's fifth part 0, 1, 2 wrote `RefOpenType`
    /// `…_CURRENTTAB`, `…_NEWTAB`, `…_NEWWINDOW`, linked or not.
    #[test]
    fn paths_from_the_document_s_folder_and_how_the_other_document_opens_are_kept() {
        let folder = std::env::temp_dir().join(format!("jueony-relative-reference-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("sub")).unwrap();
        std::fs::write(folder.join("other.hwpx"), OTHER_HWPX).unwrap();
        std::fs::write(folder.join("sub").join("other.hwpx"), OTHER_HWPX).unwrap();
        let leaf = folder.file_name().unwrap().to_str().unwrap().to_owned();
        assert_eq!(super::other_document_path(".\\sub\\other.hwpx", Some(&folder)), Some(folder.join("sub").join("other.hwpx")));
        assert_eq!(super::other_document_path("sub\\other.hwpx", Some(&folder)), None);
        assert_eq!(super::other_document_path(".\\other.hwpx", None), None);
        assert_eq!(super::super::modify_data::reference_open("?갈피1;6;0;1;2;"), 2);
        assert_eq!(super::super::modify_data::reference_open("?갈피1;6;0;1;7;"), 0);

        let mut document = open_document(HWPX).unwrap();
        let at = find(&document, "참조책갈피 ");
        let start = TextPosition { paragraph: at, byte: 0 };
        let relative = ".\\sub\\other.hwpx?갈피2";
        // Without the document's folder nothing is read from such a path.
        assert_eq!(document.cross_reference_text(start, 6, 0, relative).as_deref(), Some("?"));
        assert_eq!(document.insert_cross_reference(start, 6, 0, relative, "2", true, 2), Err(EditDocumentError::InvalidRange));
        document.set_reference_folder(Some(&folder));
        for (target, shown) in [
            (relative.to_owned(), "2"), (format!("..\\{leaf}\\other.hwpx?갈피1"), "1"), ("./sub/other.hwpx?갈피2".to_owned(), "2"),
            ("sub\\other.hwpx?갈피1".to_owned(), "?"),
        ] {
            assert_eq!(document.cross_reference_text(start, 6, 0, &target).as_deref(), Some(shown), "{target}");
        }
        assert_eq!(document.insert_cross_reference(start, 6, 0, relative, "2", true, 2).map(|caret| caret.byte), Ok(1));
        let control = document.modify_target(start).unwrap().control;
        let wanted = |open: u8| ModifyData::CrossReference { kind: 6, content: 0, target: relative.into(), shown: "2".into(), link: true, open };
        assert_eq!(document.modify_data(at, control), Some(wanted(2)));
        let xml = section_xml(&document.encode(DocumentFormat::Hwpx).unwrap());
        assert!(xml.contains(r#"<hp:stringParam name="Command">.\sub\other.hwpx?갈피2;6;0;1;2;</hp:stringParam>"#), "{xml}");
        assert!(xml.contains(r#"<hp:stringParam name="RefPath">.\sub\other.hwpx?갈피2;</hp:stringParam>"#));
        assert!(xml.contains(r#"<hp:stringParam name="RefOpenType">HWPHYPERLINK_JUMP_NEWWINDOW</hp:stringParam>"#));
        // Ctrl+클릭 leads to the whole path, opening as it says.
        let mark = open_document(OTHER_HWPX).unwrap().cross_reference_targets().into_iter().find(|item| item.target == "갈피2").unwrap().at;
        let whole = folder.join("sub").join("other.hwpx").display().to_string();
        assert_eq!(document.linked_cross_reference_at(TextPosition { paragraph: at, byte: 0 }),
            Some((0..1, ReferencePlace::OtherDocument { path: whole, at: Some(mark), open: 2 })));
        // 고치기 to 새 탭으로 changes the fifth part and `RefOpenType` alone.
        assert_eq!(document.set_modify_data(at, control, &wanted(1)), Ok(true));
        let xml = section_xml(&document.encode(DocumentFormat::Hwpx).unwrap());
        assert!(xml.contains(r#"<hp:stringParam name="Command">.\sub\other.hwpx?갈피2;6;0;1;1;</hp:stringParam>"#));
        assert!(xml.contains(r#"<hp:stringParam name="RefOpenType">HWPHYPERLINK_JUMP_NEWTAB</hp:stringParam>"#));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let Ok(bytes) = document.encode(format) else { continue };
            let again = open_document(&bytes).unwrap();
            assert_eq!(again.modify_data(at, control), Some(wanted(1)), "{format:?}");
            // Opened from nowhere, the path leads nowhere; from the folder it shows its page.
            assert!(again.cross_references_are_stale(), "{format:?}");
            again.set_reference_folder(Some(&folder));
            assert!(!again.cross_references_are_stale(), "{format:?}");
        }
        // Unlinked, it keeps how the document opens, as Hangul's `;6;0;0;2;` did.
        let unlinked = ModifyData::CrossReference { kind: 6, content: 0, target: relative.into(), shown: "2".into(), link: false, open: 1 };
        assert_eq!(document.set_modify_data(at, control, &unlinked), Ok(true));
        let xml = section_xml(&document.encode(DocumentFormat::Hwpx).unwrap());
        assert!(xml.contains(r#"<hp:stringParam name="Command">.\sub\other.hwpx?갈피2;6;0;0;1;</hp:stringParam>"#));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Hangul 2024's own document referring to another one (12-18; its folder named
    /// `C:\jueony-test` here, which is not there): the references read with the file's path,
    /// and as Hangul showed them when the file was gone every one, and the one naming the file
    /// without its folder, shows `?` after a refresh. Saving keeps Hangul's commands.
    #[test]
    fn hangul_s_references_to_another_document_read_and_refresh_as_hangul_shows_them() {
        let mut document = open_document(FROM_OTHER_HWPX).unwrap();
        let at = find(&document, "참조 ");
        assert_eq!(document.paragraph_text(at).unwrap(), "참조 1 / 2 / 갈피1 / 위 / 1 / 1. / 개요글 / 아래 / ? / ? / 개요글 / 끝");
        let found = document.modify_target(TextPosition { paragraph: at, byte: "참조 ".len() }).unwrap();
        assert_eq!(document.modify_data(at, found.control),
            Some(ModifyData::CrossReference { kind: 6, content: 0, target: "C:\\jueony-test\\other.hwpx?갈피1".into(), shown: "1".into(), link: false, open: 0 }));
        document.refresh_cross_references();
        assert_eq!(document.paragraph_text(at).unwrap(), "참조 ? / ? / ? / ? / ? / ? / ? / ? / ? / ? / ? / 끝");
        let xml = section_xml(&document.encode(DocumentFormat::Hwpx).unwrap());
        assert!(xml.contains(r#"<hp:stringParam name="Command">C\:\jueony-test\other.hwpx?#201650243;5;2;1;0;</hp:stringParam>"#));
        assert!(xml.contains(r#"<hp:stringParam name="Command">other.hwpx?갈피1;6;1;0;0;</hp:stringParam>"#));
    }
}
