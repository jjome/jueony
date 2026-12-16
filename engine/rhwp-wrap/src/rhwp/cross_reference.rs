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

use std::collections::{BTreeSet, HashMap};

use ::rhwp::model::control::{AutoNumberType, Control, Field, FieldType, Parameter, ParameterList};
use ::rhwp::model::document::Document as Model;
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::model::shape::ShapeObject;

use super::EngineDocument;
use crate::{BodyParagraph, CrossReferenceTarget, DocumentFormat, EditDocumentError, ModifyData, TextPosition};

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

/// Whether a reference can be written: a known kind and content, a 책갈피 name Hangul accepts
/// or `#` and a nonzero ID, and one line of shown text.
pub(crate) fn valid(kind: u8, content: u8, target: &str, shown: &str) -> bool {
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
    format!("?{target};{kind};{content};{tail}")
}

/// The HWPX parameters a reference names its command with, as `(name, value)`.
pub(crate) fn named_values(kind: u8, content: u8, target: &str, command: &str) -> [(&'static str, String); 4] {
    [
        ("Command", command.to_owned()),
        ("RefPath", format!("?{target};")),
        ("RefType", REF_TYPES[usize::from(kind)].to_owned()),
        ("RefContentType", REFERENCE_CONTENTS[usize::from(content)].to_owned()),
    ]
}

/// The eight parameters Hangul 2024 writes for a new reference, in its order.
fn parameters(kind: u8, content: u8, target: &str, command: &str) -> ParameterList {
    let string = |name: &str, value: String| Parameter::String { name: Some(name.to_owned()), value, preserve_space: false };
    let mut items = vec![
        Parameter::Boolean { name: Some("Fiexde".to_owned()), value: true, lexical: Some("1".to_owned()) },
        Parameter::Integer { name: Some("Prop".to_owned()), value: 0 },
    ];
    items.extend(named_values(kind, content, target, command).into_iter().map(|(name, value)| string(name, value)));
    items.push(Parameter::Boolean { name: Some("RefHyperLink".to_owned()), value: false, lexical: Some("false".to_owned()) });
    items.push(string("RefOpenType", "HWPHYPERLINK_JUMP_CURRENTTAB".to_owned()));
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

/// A listed target, and the ID it gets when a reference to it goes in (it has none yet, or
/// shares its ID with one listed before it).
struct Listed {
    target: CrossReferenceTarget,
    place: Option<Place>,
    give: Option<u32>,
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
    let Some(paragraph) = super::body_paragraph(&document.core, at) else { return Vec::new() };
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
                    if !path.is_empty() {
                        nested.insert((section, path.to_vec(), index), (met, paragraph_id(paragraph)));
                    }
                    return;
                };
                let item = &paragraph.controls[control];
                used.extend(control_id(item));
                // Where it stands in the body: itself, or the body control it is inside.
                let (anchor, outer) = path.first().map_or((index, control), |step| (step.paragraph, step.control));
                let anchor = BodyParagraph { section, paragraph: anchor };
                let at = || TextPosition { paragraph: anchor, byte: body.paragraphs.get(anchor.paragraph).map_or(0, |owner| control_byte(owner, outer)) };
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
                            target: CrossReferenceTarget { kind: BOOKMARK, target: name.clone(), label: name.clone(), number: name.clone(), text: name, at: at(), block: false },
                            place: None,
                            give: None,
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
                            target: CrossReferenceTarget { kind: BOOKMARK, target: name.clone(), label: name.clone(), number: name, text, at: at(), block: true },
                            place: None,
                            give: None,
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
                    target: CrossReferenceTarget { kind: kind as u8, target: id.to_string(), label, number, text, at: at(), block: false },
                    place: Some(place),
                    give: None,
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
            let (place, id, byte) = match item.get("cellPath").and_then(serde_json::Value::as_array) {
                None if item.get("controlIndex").is_some() => continue,
                None => (Place::Paragraph(anchor), paragraph_id(paragraph), 0),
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
                    let Some(&(holder, id)) = nested.get(&(anchor.section, path, inner)) else { continue };
                    (Place::Nested { section: anchor.section, holder }, id, control_byte(paragraph, outer))
                }
            };
            kinds[usize::from(OUTLINE)].push(Listed {
                target: CrossReferenceTarget {
                    kind: OUTLINE, target: id.to_string(), label: format!("{number}{title}"),
                    number, text: title, at: TextPosition { paragraph: anchor, byte }, block: false,
                },
                place: Some(place),
                give: None,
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
            if id == 0 || !seen.insert(id) {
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

    pub(crate) fn cross_reference_targets(&self) -> Vec<CrossReferenceTarget> {
        self.listed().into_iter().map(|entry| entry.target).collect()
    }

    /// Whether `content` is one the dialog offers for `target`: 책갈피 내용 only for a 블록
    /// 책갈피 (Hangul turns it into 책갈피 이름 when a plain 책갈피 is chosen).
    pub(crate) fn reference_content_fits(&self, kind: u8, content: u8, target: &str) -> bool {
        kind != BOOKMARK || content != TEXT
            || self.listed().iter().any(|entry| entry.target.kind == BOOKMARK && entry.target.block && entry.target.target == target)
    }

    /// What a reference standing at `from` shows for `content` of `target`, one of `targets`
    /// (Hangul 2024, 12-16): the page it is on, its number (a 책갈피's name), its caption or
    /// text (a table without a caption its row, a plain 책갈피 `?`), or 위 when it stands
    /// before the reference and 아래 otherwise. None when nothing listed is named.
    fn shown_text(&self, targets: &[CrossReferenceTarget], from: TextPosition, kind: u8, content: u8, target: &str) -> Option<String> {
        let found = targets.iter().find(|item| item.kind == kind && item.target == target)?;
        let place = |at: TextPosition| (at.paragraph.section, at.paragraph.paragraph, at.byte);
        Some(match (kind, content) {
            (_, 0) => self.caret_rect(found.at).map_or(1, |rect| rect.page_index + 1).to_string(),
            (_, 1) => found.number.clone(),
            (FOOTNOTE, TEXT) | (_, 3) => (if place(found.at) < place(from) { "위" } else { "아래" }).to_owned(),
            (BOOKMARK, TEXT) if !found.block => "?".to_owned(),
            (_, TEXT) => found.text.clone(),
            _ => return None,
        })
    }

    pub(crate) fn cross_reference_text(&self, from: TextPosition, kind: u8, content: u8, target: &str) -> Option<String> {
        contents(kind).contains(&content).then(|| self.shown_text(&self.cross_reference_targets(), from, kind, content, target)).flatten()
    }

    /// The body's references whose shown text no longer says what their target is: where the
    /// text of each starts and how long it is, its control and what it should hold.
    fn stale_references(&self) -> Vec<(TextPosition, usize, usize, ModifyData)> {
        let mut stale = Vec::new();
        let mut targets: Option<Vec<CrossReferenceTarget>> = None;
        for (section, body) in self.core.document().sections.iter().enumerate() {
            for (index, paragraph) in body.paragraphs.iter().enumerate() {
                for range in &paragraph.field_ranges {
                    if !matches!(paragraph.controls.get(range.control_idx), Some(Control::Field(field)) if field.field_type == FieldType::CrossRef) {
                        continue;
                    }
                    let at = BodyParagraph { section, paragraph: index };
                    let Some(ModifyData::CrossReference { kind, content, target, shown }) = self.modify_data(at, range.control_idx) else { continue };
                    let from = TextPosition { paragraph: at, byte: scalar_byte(&paragraph.text, range.start_char_idx) };
                    let targets = targets.get_or_insert_with(|| self.cross_reference_targets());
                    // A reference to something that is not listed keeps what it shows.
                    let Some(now) = self.shown_text(targets, from, kind, content, &target) else { continue };
                    if now != shown && valid(kind, content, &target, &now) {
                        stale.push((from, shown.len(), range.control_idx, ModifyData::CrossReference { kind, content, target, shown: now }));
                    }
                }
            }
        }
        stale
    }

    /// Whether a body reference shows something its target no longer is.
    pub(crate) fn cross_references_are_stale(&self) -> bool {
        !self.stale_references().is_empty()
    }

    /// Makes every body reference show what its target is now, as Hangul does when it opens,
    /// saves or prints a document (12-16). Returns each change: where the shown text started
    /// before any of them, and its length in bytes before and after. A reference that cannot be
    /// written again (its section is Hangul's own HWP the engine cannot rebuild) stays as it is.
    pub(crate) fn refresh_cross_references(&mut self) -> Vec<(TextPosition, usize, usize)> {
        let mut changes = Vec::new();
        // A reference in front of another in its paragraph moves it, but not its control.
        for (from, length, control, data) in self.stale_references() {
            let ModifyData::CrossReference { shown, .. } = &data else { continue };
            let now = shown.len();
            if self.set_modify_data(from.paragraph, control, &data) == Ok(true) {
                changes.push((from, length, now));
            }
        }
        changes
    }

    /// The ID to give for a reference to `target` of `kind`: None when it has one (or is a
    /// 책갈피). A target that is not listed is refused unless it is `unchanged` (what the
    /// reference names already).
    pub(crate) fn reference_target_id(&self, kind: u8, target: &str, unchanged: bool) -> Result<Option<(Place, u32)>, EditDocumentError> {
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
        &mut self, at: TextPosition, kind: u8, content: u8, target: &str, shown: &str,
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
            if !super::preservation::raw_section_can_rebuild(original, &super::preservation::copy_section_model(original)) {
                return Err(UnsupportedContent);
            }
        }
        let text = &self.core.document().sections.get(section).ok_or(InvalidRange)?.paragraphs.get(paragraph).ok_or(InvalidRange)?.text;
        let char_offset = text.get(..at.byte).ok_or(InvalidRange)?.chars().count();
        let wanted = ModifyData::CrossReference { kind, content, target: target.to_owned(), shown: shown.to_owned() };
        let command = command(kind, content, target, "0;0;");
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
                instance_id: field.instance_id,
                parameters: parameters(kind, content, target, &command),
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
                let listed = kind == BOOKMARK || candidate.cross_reference_targets().iter().any(|item| item.kind == kind && item.target == target);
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
                check(&EngineDocument::open(&self.encode(*format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?)?;
            }
            Ok(TextPosition { paragraph: at.paragraph, byte: at.byte + shown.len() })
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
        ModifyData, ModifyKind, NewDocument, TextPosition, TextRange,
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
                let Some(ModifyData::CrossReference { kind: got, content: code, target, shown: seen }) = data else { panic!("{label} {start}") };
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
                let ModifyData::CrossReference { kind, content, target, shown } = data else { unreachable!() };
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
            let (mut checked, mut pages) = (0, Vec::new());
            for (name, from, data) in bracketed(&document) {
                let ModifyData::CrossReference { kind, content, target, shown } = data else { unreachable!() };
                assert!(targets.iter().any(|item| item.kind == kind && item.target == target), "{label} {name}: {target}");
                let worked_out = document.cross_reference_text(from, kind, content, &target);
                // Hangul lays the body's last paragraph out on page 2; Jueony keeps it on page 1.
                if content == 0 && shown == "2" {
                    pages.push((name, worked_out));
                    continue;
                }
                assert_eq!(worked_out, Some(shown), "{label} {name}");
                checked += 1;
            }
            assert_eq!(checked, 3 * 4 + 3 * 4 + 3 * 2 + 5 * 4 - 3, "{label}");
            let one = || Some("1".to_owned());
            assert_eq!(pages, [("P2-0".to_owned(), one()), ("Q2-0".to_owned(), one()), ("E2-0".to_owned(), one())], "{label}");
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
            document.insert_cross_reference(at, 5, 2, &second, "상자둘째").unwrap();
            document.insert_cross_reference(at, 5, 1, &box_heading, "3.").unwrap();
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
            (3, ModifyData::CrossReference { kind: 6, content: 2, target: "덩이".into(), shown: "블록".into() }),
            (2, ModifyData::CrossReference { kind: 5, content: 1, target: named("2.칸제목"), shown: "2.".into() }),
            (1, ModifyData::CrossReference { kind: 0, content: 2, target: named("표 2 속표글"), shown: "표 2 속표글".into() }),
        ];
        for (offset, data) in &wanted {
            let ModifyData::CrossReference { kind, content, target, shown } = data else { unreachable!() };
            let at = TextPosition { paragraph: end, byte: start + offset };
            assert_eq!(document.cross_reference_text(at, *kind, *content, target).as_ref(), Some(shown));
            document.insert_cross_reference(at, *kind, *content, target, shown).unwrap();
        }
        let text = "끝 문단a표 2 속표글b2.c블록";
        assert_eq!(document.paragraph_text(end).unwrap(), text);
        let at = TextPosition { paragraph: end, byte: start };
        assert_eq!(document.insert_cross_reference(at, 6, 2, "갈피1", "?"), Err(EditDocumentError::InvalidRange));
        let first = document.modify_target(TextPosition { paragraph: end, byte: start + 1 }).unwrap();
        let plain = ModifyData::CrossReference { kind: 6, content: 2, target: "갈피1".into(), shown: "?".into() };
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
        made.insert_cross_reference(TextPosition { paragraph: body(2), byte: 1 }, 5, 1, &heading.target, "1.").unwrap();
        made.insert_cross_reference(TextPosition { paragraph: body(3), byte: 1 }, 5, 2, &heading.target, "제목").unwrap();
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
                    let result = document.insert_cross_reference(put, 0, 1, &table.target, "N");
                    assert_eq!(result, Ok(TextPosition { paragraph: at, byte: byte + 1 }), "{label} {text:?} at {byte}");
                    let wanted = format!("{}N{}", &text[..byte], &text[byte..]);
                    let reopened = open_document(&document.encode(format).unwrap()).unwrap();
                    for read in [&document, &reopened] {
                        assert_eq!(read.paragraph_text(at).unwrap(), wanted, "{label} at {byte}");
                        let new = ModifyData::CrossReference { kind: 0, content: 1, target: table.target.clone(), shown: "N".into() };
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
        let longer = ModifyData::CrossReference { kind, content: 0, target, shown: "12".into() };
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
}
