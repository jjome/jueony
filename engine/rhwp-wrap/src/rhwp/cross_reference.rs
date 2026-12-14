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

use std::collections::BTreeSet;

use ::rhwp::model::control::{Control, Field, FieldType, Parameter, ParameterList};
use ::rhwp::model::document::Document as Model;
use ::rhwp::model::paragraph::Paragraph;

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

/// The 참조 내용 codes for `kind`, in its dialog's order.
pub(crate) fn contents(kind: u8) -> &'static [u8] {
    match kind {
        0..=2 | OUTLINE => &[0, 1, 2, 3],
        FOOTNOTE => &[0, 1, 2],
        4 => &[0, 1],
        BOOKMARK => &[0, 1, 3],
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

/// Where a target's ID is kept: a heading paragraph, or a control of a body paragraph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    Paragraph(BodyParagraph),
    Control(BodyParagraph, usize),
}

impl Place {
    pub(crate) fn section(self) -> usize {
        match self {
            Place::Paragraph(at) | Place::Control(at, _) => at.section,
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

fn paragraph_id(paragraph: &Paragraph) -> u32 {
    paragraph.raw_header_extra.get(6..10).map_or(0, |bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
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
    let at = match place {
        Place::Paragraph(at) | Place::Control(at, _) => at,
    };
    let paragraph = model.sections.get_mut(at.section).and_then(|section| section.paragraphs.get_mut(at.paragraph))
        .ok_or(EditDocumentError::InvalidRange)?;
    match place {
        Place::Paragraph(_) => {
            // HWP keeps it at bytes 6..10 of the PARA_HEADER tail, HWPX as `hp:p id`.
            if paragraph.raw_header_extra.len() < 10 {
                paragraph.raw_header_extra.resize(10, 0);
            }
            paragraph.raw_header_extra[6..10].copy_from_slice(&id.to_le_bytes());
        }
        Place::Control(_, control) => match paragraph.controls.get_mut(control) {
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
        let mut counts = [0_u32; 5];
        for (section, body) in document.sections.iter().enumerate() {
            for (index, paragraph) in body.paragraphs.iter().enumerate() {
                used.insert(paragraph_id(paragraph));
                used.extend(paragraph.controls.iter().filter_map(control_id));
                let anchor = BodyParagraph { section, paragraph: index };
                let positions = paragraph.control_text_positions();
                for (control, item) in paragraph.controls.iter().enumerate() {
                    let at = TextPosition {
                        paragraph: anchor,
                        byte: positions.get(control).map_or(0, |&scalar| scalar_byte(&paragraph.text, scalar)),
                    };
                    let (kind, caption, note) = match item {
                        Control::Table(table) => (0, table.caption.as_ref(), None),
                        Control::Picture(picture) => (1, picture.caption.as_ref(), None),
                        Control::Equation(equation) => (2, equation.caption.as_ref(), None),
                        Control::Footnote(note) => (3, None, Some((&note.paragraphs, note.number_shape, note.user_char, note.before_decoration_letter, note.after_decoration_letter))),
                        Control::Endnote(note) => (4, None, Some((&note.paragraphs, note.number_shape, note.user_char, note.before_decoration_letter, note.after_decoration_letter))),
                        _ => continue,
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
                            let label = if caption.is_empty() { format!("{} {number}", KIND_NAMES[kind]) } else { caption.clone() };
                            (label, number, caption)
                        }
                    };
                    let id = control_id(item).unwrap_or(0);
                    kinds[kind].push(Listed {
                        target: CrossReferenceTarget { kind: kind as u8, target: id.to_string(), label, number, text, at },
                        place: Some(Place::Control(anchor, control)),
                        give: None,
                    });
                }
            }
        }
        // 개요 headings in the body, numbered as they are drawn.
        let outline: serde_json::Value = self.core.get_outline_navigation_native().ok()
            .and_then(|json| serde_json::from_str(&json).ok()).unwrap_or_default();
        for item in outline["outline"].as_array().map_or(&[][..], Vec::as_slice) {
            if item.get("cellPath").is_some() || item.get("controlIndex").is_some() {
                continue;
            }
            let (Some(section), Some(index)) = (item["section"].as_u64(), item["paragraph"].as_u64()) else { continue };
            let anchor = BodyParagraph { section: section as usize, paragraph: index as usize };
            let Some(paragraph) = super::body_paragraph(&self.core, anchor) else { continue };
            let number = item["number"].as_str().unwrap_or("").to_owned();
            let title = item["title"].as_str().unwrap_or("").trim().to_owned();
            if title.is_empty() {
                continue;
            }
            kinds[usize::from(OUTLINE)].push(Listed {
                target: CrossReferenceTarget {
                    kind: OUTLINE, target: paragraph_id(paragraph).to_string(), label: format!("{number}{title}"),
                    number, text: title, at: TextPosition { paragraph: anchor, byte: 0 },
                },
                place: Some(Place::Paragraph(anchor)),
                give: None,
            });
        }
        for bookmark in self.body_bookmarks().unwrap_or_default() {
            kinds[usize::from(BOOKMARK)].push(Listed {
                target: CrossReferenceTarget {
                    kind: BOOKMARK, target: bookmark.name.clone(), label: bookmark.name.clone(),
                    number: bookmark.name.clone(), text: bookmark.name, at: bookmark.position,
                },
                place: None,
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
        if !valid(kind, content, target, shown) {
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
                // where they stand.
                let found = candidate.modify_target(at).filter(|found| found.kind == crate::ModifyKind::CrossReference)
                    .and_then(|found| candidate.modify_data(at.paragraph, found.control));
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
            assert_eq!(rows(&targets, 0), [row("표 1 표글", "1", "표 1 표글"), row("표 2", "2", "")], "{label}");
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
        }
    }

    /// 상호 참조 고치기 changes a reference to another kind, content and target in place, as one
    /// edit; the file keeps it, and the heading keeps the ID Hangul gave it.
    #[test]
    fn modify_changes_a_reference_to_any_kind_and_keeps_it_through_saving() {
        let mut document = open_document(HWPX).unwrap();
        let targets = document.cross_reference_targets();
        let target = |kind: u8, index: usize| targets.iter().filter(|item| item.kind == kind).nth(index).unwrap().target.clone();
        let wanted = [
            ("참조표 ", ModifyData::CrossReference { kind: 5, content: 1, target: target(5, 0), shown: "1.".into() }, "참조표 1. 끝"),
            ("참조각주 ", ModifyData::CrossReference { kind: 4, content: 0, target: target(4, 0), shown: "1".into() }, "참조각주 1 끝"),
            ("참조책갈피 ", ModifyData::CrossReference { kind: 0, content: 2, target: target(0, 1), shown: "표 2".into() }, "참조책갈피 표 2 끝"),
            ("참조개요 ", ModifyData::CrossReference { kind: 3, content: 2, target: target(3, 0), shown: "위".into() }, "참조개요 위 끝"),
            ("참조그림 ", ModifyData::CrossReference { kind: 6, content: 1, target: "갈피1".into(), shown: "갈피1".into() }, "참조그림 갈피1 끝"),
        ];
        let mut places = Vec::new();
        for (start, data, text) in &wanted {
            let (at, control, _) = reference(&document, start);
            assert!(document.set_modify_data(at, control, data).unwrap(), "{start}");
            assert!(!document.set_modify_data(at, control, data).unwrap(), "{start}: the same again");
            assert_eq!(document.paragraph_text(at).unwrap(), *text);
            assert_eq!(document.modify_data(at, control).as_ref(), Some(data), "{start}");
            places.push((at, control));
        }
        // Hangul's HWPX references carry parameters HWP cannot hold, so the file stays HWPX.
        for format in [DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            let listed = reopened.cross_reference_targets();
            for ((at, control), (start, data, text)) in places.iter().zip(&wanted) {
                assert_eq!(reopened.paragraph_text(*at).unwrap(), *text, "{format:?}");
                let read = reopened.modify_data(*at, *control);
                assert_eq!(read.as_ref(), Some(data), "{format:?} {start}");
                let Some(ModifyData::CrossReference { kind, target, .. }) = read else { unreachable!() };
                assert!(listed.iter().any(|item| item.kind == kind && item.target == target), "{format:?} {start}: {target}");
            }
        }
    }

    /// Every listed target, each reference after its own letter so none runs into another.
    #[test]
    fn a_reference_goes_in_for_every_kind_and_survives_saving() {
        let mut document = open_document(HWPX).unwrap();
        let end = find(&document, "끝 문단");
        let letters = "abcdefgh";
        let start = "끝 문단".len();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: end, bytes: start..start }, replacement: letters }).unwrap();
        let targets = document.cross_reference_targets();
        assert_eq!(targets.len(), letters.len());
        let mut put = Vec::new();
        // From the last letter back, so the places before it stay.
        for (index, item) in targets.iter().enumerate().rev() {
            let at = TextPosition { paragraph: end, byte: start + index + 1 };
            let content = *super::contents(item.kind).last().unwrap();
            let shown = format!("[{}]", item.number);
            let after = document.insert_cross_reference(at, item.kind, content, &item.target, &shown).unwrap();
            assert_eq!(after.byte, at.byte + shown.len());
            put.push((letters.as_bytes()[index] as char, ModifyData::CrossReference { kind: item.kind, content, target: item.target.clone(), shown }));
        }
        let text = "끝 문단a[1]b[2]c[1]d[1]e[1]f[1]g[1.]h[갈피1]";
        assert_eq!(document.paragraph_text(end).unwrap(), text);
        let reopened = open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        for read in [&document, &reopened] {
            assert_eq!(read.paragraph_text(end).unwrap(), text);
            for (letter, data) in &put {
                let at = TextPosition { paragraph: end, byte: text.find(*letter).unwrap() + 1 };
                let found = read.modify_target(at).unwrap();
                assert_eq!(found.kind, ModifyKind::CrossReference, "{letter}");
                assert_eq!(read.modify_data(end, found.control).as_ref(), Some(data), "{letter}");
            }
        }
    }

    /// A heading or note Jueony made has no ID: the reference gives it one in the same edit,
    /// and an HWP or HWPX save keeps it, so the reference still names it.
    #[test]
    fn a_target_without_an_id_gets_one_that_survives_both_formats() {
        let mut made = new_document(NewDocument::default()).unwrap();
        made.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: body(0), bytes: 0..0 }, replacement: "제목 본문 셋째 넷째" }).unwrap();
        for split in ["제목 본문 셋째", "제목 본문", "제목"] {
            made.apply(DocumentEdit::SplitParagraph { at: TextPosition { paragraph: body(0), byte: split.len() } }).unwrap();
        }
        made.set_body_paragraph_outline(body(0), Some(0)).unwrap();
        made.add_body_note(TextPosition { paragraph: body(1), byte: " 본문".len() }, crate::BodyNoteKind::Footnote).unwrap();
        // Saved and opened again, as a file Jueony wrote.
        let mut document = open_document(&made.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        let targets = document.cross_reference_targets();
        let heading = targets.iter().find(|item| item.kind == 5).expect("the heading").clone();
        assert_eq!((heading.label.as_str(), heading.number.as_str(), heading.text.as_str()), ("1.제목", "1.", "제목"));
        let note = targets.iter().find(|item| item.kind == 3).expect("the footnote").clone();
        let wanted = [
            (body(2), ModifyData::CrossReference { kind: 3, content: 1, target: note.target.clone(), shown: "1".into() }, " 1셋째"),
            (body(3), ModifyData::CrossReference { kind: 5, content: 2, target: heading.target.clone(), shown: "제목".into() }, " 제목넷째"),
        ];
        for (paragraph, data, text) in &wanted {
            let ModifyData::CrossReference { kind, content, target, shown } = data else { unreachable!() };
            document.insert_cross_reference(TextPosition { paragraph: *paragraph, byte: 1 }, *kind, *content, target, shown).unwrap();
            assert_eq!(document.paragraph_text(*paragraph).unwrap(), *text);
        }
        let named = |list: &[CrossReferenceTarget]| list.iter().map(|item| (item.kind, item.target.clone())).collect::<Vec<_>>();
        assert_eq!(named(&document.cross_reference_targets()), named(&targets), "the IDs they were listed with");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(named(&reopened.cross_reference_targets()), named(&targets), "{format:?}");
            for (paragraph, data, text) in &wanted {
                assert_eq!(reopened.paragraph_text(*paragraph).unwrap(), *text, "{format:?}");
                let found = reopened.modify_target(TextPosition { paragraph: *paragraph, byte: 1 }).unwrap();
                assert_eq!(reopened.modify_data(*paragraph, found.control).as_ref(), Some(data), "{format:?}");
            }
        }
    }

    #[test]
    fn what_hangul_cannot_write_is_refused_and_leaves_the_document() {
        let mut document = open_document(HWPX).unwrap();
        let before = document.encode(DocumentFormat::Hwpx).unwrap();
        let (at, control, _) = reference(&document, "참조표 ");
        let table = document.cross_reference_targets()[0].target.clone();
        let picture = document.cross_reference_targets().iter().find(|item| item.kind == 1).unwrap().target.clone();
        for data in [
            // A 미주 has no 내용, a 책갈피 no 2, and there are seven kinds.
            ModifyData::CrossReference { kind: 4, content: 2, target: table.clone(), shown: "1".into() },
            ModifyData::CrossReference { kind: 6, content: 2, target: "갈피1".into(), shown: "1".into() },
            ModifyData::CrossReference { kind: 7, content: 0, target: table.clone(), shown: "1".into() },
            // A table's ID named as a picture, and IDs that name nothing.
            ModifyData::CrossReference { kind: 1, content: 0, target: table.clone(), shown: "1".into() },
            ModifyData::CrossReference { kind: 0, content: 0, target: picture, shown: "1".into() },
            ModifyData::CrossReference { kind: 0, content: 0, target: "#12".into(), shown: "1".into() },
            ModifyData::CrossReference { kind: 0, content: 0, target: "#x1".into(), shown: "1".into() },
            ModifyData::CrossReference { kind: 0, content: 0, target: table.clone(), shown: "두\n줄".into() },
        ] {
            assert!(document.set_modify_data(at, control, &data).is_err(), "{data:?}");
            let ModifyData::CrossReference { kind, content, target, shown } = &data else { unreachable!() };
            let end = TextPosition { paragraph: at, byte: document.paragraph_text(at).unwrap().len() };
            assert_eq!(document.insert_cross_reference(end, *kind, *content, target, shown), Err(EditDocumentError::InvalidRange), "{data:?}");
        }
        assert_eq!(document.encode(DocumentFormat::Hwpx).unwrap(), before);
    }
}
