//! 고치기 (Ctrl+N,K) for the controls whose own data its dialog edits: 하이퍼링크, 누름틀, 글자
//! 겹치기, 색인 표시 and 숨은 설명.
//!
//! Hangul 2024 (12-14, a private COM instance, fixture `hangul-modify.*`): `ModifyCtrl` opens
//! 하이퍼링크 고치기 (고치기, 취소, 링크 지우기) and 필드 입력 고치기 (the 누름틀 tab alone, 고치기),
//! and reopens 글자 겹치기 and 색인 표시 with the control's values and 넣기, which changes that
//! control in place. 숨은 설명 opens its own text for editing. After `ModifyHyperlink` with a new
//! text and address the link kept its field ID and the first character's 글자 모양, and both
//! `Command` and `Path` named the new address.

use ::rhwp::document_core::hyperlink::HyperlinkTarget;
use ::rhwp::model::control::{Control, Field, FieldType, Parameter};
use ::rhwp::model::paragraph::{LineSeg, Paragraph};
use ::rhwp::DocumentCore;

use super::preservation::{copy_section_model, raw_section_can_rebuild};
use super::{body_paragraph, EngineDocument};
use crate::{BodyParagraph, EditDocumentError, ModifyData};

/// 글자 겹치기 takes up to nine letters.
const MAX_OVERLAP: usize = 9;
/// The shapes the formats store: 테두리 없음 to 반전된 삼각형 문자.
const MAX_SHAPE: u8 = 6;

fn plain(text: &str, limit: usize) -> bool {
    text.chars().count() <= limit && !text.chars().any(char::is_control)
}

/// Whether `data` is something the dialog may store.
fn valid(data: &ModifyData) -> bool {
    match data {
        ModifyData::Hyperlink { uri, .. } if uri.is_empty() => true,
        ModifyData::Hyperlink { text, uri } => !text.trim().is_empty() && plain(text, 1024) && plain(uri, 2048),
        ModifyData::ClickHere { guide, memo, name, .. } => plain(guide, 256) && plain(memo, 1024) && plain(name, 64),
        ModifyData::CharOverlap { chars, shape } => {
            let count = chars.chars().count();
            (1..=MAX_OVERLAP).contains(&count) && !chars.trim().is_empty() && plain(chars, MAX_OVERLAP) && *shape <= MAX_SHAPE
        }
        ModifyData::IndexMark { first, second } => !first.trim().is_empty() && plain(first, 256) && plain(second, 256),
        ModifyData::HiddenComment { text } => text.split('\n').all(|line| plain(line, 4096)),
    }
}

/// The letters of a 글자 겹치기 as the dialog shows them. Hangul's HWP keeps them as its own
/// symbol codes (the fixture's "12" is U+F0289 U+F0294 there, plain "12" in HWPX); codes the
/// engine cannot read as letters stay as they are.
fn overlap_text(chars: &[char]) -> String {
    chars.iter().map(|&ch| ::rhwp::renderer::composer::char_overlap_display_text(ch, true)).collect()
}

fn read(core: &DocumentCore, target: BodyParagraph, control: usize) -> Option<ModifyData> {
    let paragraph = body_paragraph(core, target)?;
    Some(match paragraph.controls.get(control)? {
        Control::Field(field) if field.field_type == FieldType::Hyperlink => {
            let links = core.hyperlinks_native(&HyperlinkTarget::body(target.section, target.paragraph)).ok()?;
            let link = links.into_iter().find(|link| link.field_id == field.field_id)?;
            // A plain web link shows its address; a file, Hangul document or e-mail link, or one
            // with 설명할 문자열, its whole command so the dialog can show every part.
            let uri = super::hyperlinks::link_address(&field.command).unwrap_or(link.uri);
            ModifyData::Hyperlink { text: link.text, uri }
        }
        Control::Field(field) if field.field_type == FieldType::ClickHere => ModifyData::ClickHere {
            guide: field.guide_text().unwrap_or("").to_owned(),
            memo: field.memo_text().unwrap_or("").to_owned(),
            name: field.ctrl_data_name.clone().filter(|name| !name.is_empty())
                .or_else(|| field.extract_wstring_value("Name:").map(str::to_owned))
                .unwrap_or_default(),
            editable: field.is_editable_in_form(),
        },
        Control::CharOverlap(overlap) => ModifyData::CharOverlap { chars: overlap_text(&overlap.chars), shape: overlap.border_type },
        Control::IndexMark(mark) => ModifyData::IndexMark { first: mark.first_key.clone(), second: mark.second_key.clone() },
        // Only plain text can be shown and written back; a comment holding objects is left alone.
        Control::HiddenComment(comment) if comment.paragraphs.iter().all(|paragraph| paragraph.controls.is_empty()) => {
            ModifyData::HiddenComment { text: comment.paragraphs.iter().map(|paragraph| paragraph.text.as_str()).collect::<Vec<_>>().join("\n") }
        }
        _ => return None,
    })
}

/// The CTRL_DATA record of a 누름틀 with its field name `name`, keeping the header Hangul wrote.
fn rename_record(record: &mut Option<Vec<u8>>, name: &str) {
    let Some(existing) = record.as_ref().filter(|existing| existing.len() >= 12) else { return };
    let units: Vec<u16> = name.encode_utf16().collect();
    let mut data = existing[..10].to_vec();
    data.extend_from_slice(&(units.len() as u16).to_le_bytes());
    for unit in units {
        data.extend_from_slice(&unit.to_le_bytes());
    }
    *record = Some(data);
}

fn set_click_here(field: &mut Field, record: Option<&mut Option<Vec<u8>>>, guide: &str, memo: &str, name: &str, editable: bool) {
    // The parameters are written again from the model, which now holds the new values.
    field.raw_parameters_xml = None;
    if field.guide_text().unwrap_or("") != guide || field.memo_text().unwrap_or("") != memo {
        let command = Field::build_clickhere_command(guide, memo);
        for item in &mut field.parameters.items {
            if let Parameter::String { name: Some(key), value, .. } = item {
                match key.as_str() {
                    "Command" => *value = command.clone(),
                    "Direction" => *value = guide.to_owned(),
                    "HelpState" => *value = memo.to_owned(),
                    _ => {}
                }
            }
        }
        field.command = command;
    }
    // 양식 모드에서 편집 가능 is bit 0 of the field's properties and of its `Prop` parameter.
    for item in &mut field.parameters.items {
        if let Parameter::Integer { name: Some(key), value } = item {
            if key == "Prop" {
                *value = (*value & !1) | i64::from(editable);
            }
        }
    }
    field.properties = (field.properties & !1) | u32::from(editable);
    field.ctrl_data_name = (!name.is_empty()).then(|| name.to_owned());
    if let Some(record) = record {
        rename_record(record, name);
    }
}

/// The 숨은 설명 paragraphs for `text`, a paragraph a line, each in the look of the first one.
fn comment_paragraphs(old: &[Paragraph], text: &str) -> Vec<Paragraph> {
    let template = old.first().cloned().unwrap_or_else(Paragraph::new_empty);
    text.split('\n').map(|line| {
        let mut paragraph = Paragraph::new_empty_like(&template);
        if let Some(line_seg) = template.line_segs.first() {
            paragraph.line_segs = vec![LineSeg { text_start: 0, ..line_seg.clone() }];
        }
        paragraph.insert_text_at(0, line);
        paragraph
    }).collect()
}

fn write(paragraph: &mut Paragraph, control: usize, data: &ModifyData) -> Result<(), EditDocumentError> {
    let record = paragraph.ctrl_data_records.get_mut(control);
    match (paragraph.controls.get_mut(control), data) {
        (Some(Control::Field(field)), ModifyData::ClickHere { guide, memo, name, editable }) if field.field_type == FieldType::ClickHere => {
            set_click_here(field, record, guide, memo, name, *editable);
        }
        (Some(Control::CharOverlap(overlap)), ModifyData::CharOverlap { chars, shape }) => {
            // Letters that read the same keep the codes the file stored them in.
            if overlap_text(&overlap.chars) != *chars {
                overlap.chars = chars.chars().collect();
            }
            overlap.border_type = *shape;
        }
        (Some(Control::IndexMark(mark)), ModifyData::IndexMark { first, second }) => {
            mark.first_key = first.clone();
            mark.second_key = second.clone();
        }
        (Some(Control::HiddenComment(comment)), ModifyData::HiddenComment { text }) => {
            comment.paragraphs = comment_paragraphs(&comment.paragraphs, text);
        }
        _ => return Err(EditDocumentError::InvalidRange),
    }
    Ok(())
}

impl EngineDocument {
    pub(crate) fn modify_data(&self, target: BodyParagraph, control: usize) -> Option<ModifyData> {
        read(&self.core, target, control)
    }

    pub(crate) fn set_modify_data(&mut self, target: BodyParagraph, control: usize, data: &ModifyData) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let current = self.modify_data(target, control).ok_or(InvalidRange)?;
        if std::mem::discriminant(&current) != std::mem::discriminant(data) || !valid(data) {
            return Err(InvalidRange);
        }
        if current == *data {
            return Ok(false);
        }
        if let (ModifyData::Hyperlink { text: old_text, uri: old_uri }, ModifyData::Hyperlink { text, uri }) = (&current, data) {
            let Some(Control::Field(field)) = body_paragraph(&self.core, target).and_then(|paragraph| paragraph.controls.get(control)) else {
                return Err(InvalidRange);
            };
            let field_id = field.field_id;
            let link = HyperlinkTarget::body(target.section, target.paragraph);
            if uri.is_empty() {
                // 링크 지우기: the link goes and its text takes the paragraph style's look back,
                // keeping the link's size, as Hangul 2024 does (12-14).
                let before = self.body_hyperlinks(target).len();
                self.atomic_edit(|core| core.remove_hyperlink_plain_native(&link, field_id).map_err(|_| UnsupportedContent))?;
                return (self.body_hyperlinks(target).len() + 1 == before).then_some(true).ok_or(EditFailed);
            }
            let command = super::hyperlinks::link_command(uri)?;
            // The address and the shown text change in one step, as Hangul's 고치기 does.
            self.atomic_edit(|core| {
                if uri != old_uri {
                    core.set_hyperlink_command_native(&link, field_id, &command).map_err(|_| UnsupportedContent)?;
                }
                if text != old_text {
                    core.replace_hyperlink_text_native(&link, field_id, text).map_err(|_| UnsupportedContent)?;
                }
                (read(core, target, control).as_ref() == Some(data)).then_some(()).ok_or(EditFailed)
            })?;
            return Ok(true);
        }
        let original = self.core.document().sections.get(target.section).ok_or(InvalidRange)?;
        if !raw_section_can_rebuild(original, &copy_section_model(original)) {
            return Err(UnsupportedContent);
        }
        let mut staged = self.core.document().clone();
        let section = staged.sections.get_mut(target.section).ok_or(InvalidRange)?;
        write(section.paragraphs.get_mut(target.paragraph).ok_or(InvalidRange)?, control, data)?;
        section.raw_stream = None;
        self.atomic_edit(|core| {
            core.set_document(staged);
            (read(core, target, control).as_ref() == Some(data)).then_some(()).ok_or(EditFailed)
        })?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use crate::{open_document, BodyParagraph, DocumentFormat, ModifyData, ModifyKind, TextPosition};

    const HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-modify.hwp");
    const HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-modify.hwpx");

    fn body(paragraph: usize) -> BodyParagraph {
        BodyParagraph { section: 0, paragraph }
    }

    /// The formats a fixture opened from `label` can be saved in.
    fn saved_formats(label: &str) -> Vec<DocumentFormat> {
        if label == "hwpx" { vec![DocumentFormat::Hwpx] } else { vec![DocumentFormat::Hwp, DocumentFormat::Hwpx] }
    }

    /// The control 고치기 finds in paragraph `paragraph` from `caret` (bytes), and its kind.
    fn target(document: &crate::Document, paragraph: usize, caret: usize) -> (ModifyKind, usize) {
        let found = document.modify_target(TextPosition { paragraph: body(paragraph), byte: caret })
            .unwrap_or_else(|| panic!("nothing in {paragraph} at {caret}"));
        (found.kind, found.control)
    }

    /// The fixture Hangul 2024 saved: 앞 [링크글 → https://example.com/a], 누름 [누름틀 안내문/메모말/
    /// 이름1], 겹침 [글자 겹치기 12 in a circle], 색인낱말 [색인 표시 첫낱말/둘낱말], 설명 [숨은 설명 숨은글].
    #[test]
    fn modify_reads_what_hangul_saved_in_both_formats() {
        for (label, bytes) in [("hwp", HWP), ("hwpx", HWPX)] {
            let document = open_document(bytes).unwrap();
            let (kind, control) = target(&document, 0, "앞 ".len());
            assert_eq!(kind, ModifyKind::Hyperlink, "{label}");
            assert_eq!(document.modify_data(body(0), control),
                Some(ModifyData::Hyperlink { text: "링크글".into(), uri: "https://example.com/a".into() }), "{label}");
            let (kind, control) = target(&document, 1, "누름 ".len());
            assert_eq!(kind, ModifyKind::ClickHere, "{label}");
            assert_eq!(document.modify_data(body(1), control), Some(ModifyData::ClickHere {
                guide: "안내문".into(), memo: "메모말".into(), name: "이름1".into(), editable: true,
            }), "{label}");
            let end = |paragraph: usize| document.paragraph_text(body(paragraph)).unwrap().len();
            let (kind, control) = target(&document, 2, end(2));
            assert_eq!(kind, ModifyKind::CharOverlap, "{label}");
            let Some(ModifyData::CharOverlap { chars, shape }) = document.modify_data(body(2), control) else { panic!("{label}") };
            assert_eq!(shape, 1, "{label}");
            // Hangul's HWP keeps the letters as its own symbol codes the engine does not read as "12".
            if label == "hwpx" {
                assert_eq!(chars, "12");
            } else {
                assert_eq!(chars.chars().count(), 2, "{chars:?}");
            }
            let (kind, control) = target(&document, 3, end(3));
            assert_eq!(kind, ModifyKind::IndexMark, "{label}");
            assert_eq!(document.modify_data(body(3), control),
                Some(ModifyData::IndexMark { first: "첫낱말".into(), second: "둘낱말".into() }), "{label}");
            let (kind, control) = target(&document, 4, end(4));
            assert_eq!(kind, ModifyKind::HiddenComment, "{label}");
            assert_eq!(document.modify_data(body(4), control), Some(ModifyData::HiddenComment { text: "숨은글".into() }), "{label}");
            for format in saved_formats(label) {
                document.encode(format).unwrap_or_else(|error| panic!("{label} → {format:?} unchanged: {error:?}"));
            }
            // Hangul's HWPX link and 누름틀 carry parameters HWP cannot hold; the wrapper refuses that
            // save before any 고치기.
            if label == "hwpx" {
                assert_eq!(document.encode(DocumentFormat::Hwp), Err(crate::EncodeDocumentError::ContentLoss));
            }
            // From after the link Hangul finds nothing. The empty 누름틀 has one text position for
            // before, inside and after it, so Jueony takes it as before or inside (Hangul opens it
            // from both).
            assert_eq!(document.modify_target(TextPosition { paragraph: body(0), byte: end(0) }), None, "{label}");
        }
    }

    #[test]
    fn modify_changes_each_control_in_place_and_keeps_it_through_saving() {
        for (label, bytes) in [("hwp", HWP), ("hwpx", HWPX)] {
            let mut document = open_document(bytes).unwrap();
            let control = |document: &crate::Document, paragraph: usize, caret: usize| target(document, paragraph, caret).1;
            let end = |document: &crate::Document, paragraph: usize| document.paragraph_text(body(paragraph)).unwrap().len();
            let link = control(&document, 0, "앞 ".len());
            let field = control(&document, 1, "누름 ".len());
            let overlap = control(&document, 2, end(&document, 2));
            let mark = control(&document, 3, end(&document, 3));
            let comment = control(&document, 4, end(&document, 4));
            let wanted = [
                (0, link, ModifyData::Hyperlink { text: "새 글자".into(), uri: "https://example.org/b".into() }),
                (1, field, ModifyData::ClickHere { guide: "새 안내".into(), memo: "새 메모".into(), name: "이름2".into(), editable: false }),
                (2, overlap, ModifyData::CharOverlap { chars: "34".into(), shape: 3 }),
                (3, mark, ModifyData::IndexMark { first: "고친낱말".into(), second: String::new() }),
                (4, comment, ModifyData::HiddenComment { text: "첫 줄\n둘째 줄".into() }),
            ];
            for (paragraph, control, data) in &wanted {
                let before = document.paragraph_text(body(*paragraph)).unwrap().to_owned();
                assert!(document.set_modify_data(body(*paragraph), *control, data).unwrap(), "{label} {data:?}");
                // The same values again change nothing.
                assert!(!document.set_modify_data(body(*paragraph), *control, data).unwrap(), "{label} {data:?}");
                if *paragraph != 0 {
                    assert_eq!(document.paragraph_text(body(*paragraph)).unwrap(), before, "{label} {data:?}");
                }
            }
            assert_eq!(document.paragraph_text(body(0)).unwrap(), "앞 새 글자", "{label}");
            assert_eq!(document.body_hyperlinks(body(0)), vec![("앞 ".len().."앞 새 글자".len(), "https://example.org/b".to_owned())], "{label}");
            for format in saved_formats(label) {
                let encoded = document.encode(format).unwrap_or_else(|error| panic!("{label} → {format:?}: {error:?}"));
                let reopened = open_document(&encoded).unwrap();
                for (paragraph, control, data) in &wanted {
                    assert_eq!(reopened.modify_data(body(*paragraph), *control).as_ref(), Some(data), "{label} → {format:?}");
                }
            }
        }
    }

    /// 링크 지우기 (an empty address): the link goes and its text stays.
    #[test]
    fn modify_removes_a_link_and_keeps_its_text() {
        for (label, bytes) in [("hwp", HWP), ("hwpx", HWPX)] {
            let mut document = open_document(bytes).unwrap();
            let (_, link) = target(&document, 0, "앞 ".len());
            let remove = ModifyData::Hyperlink { text: "링크글".into(), uri: String::new() };
            assert!(document.set_modify_data(body(0), link, &remove).unwrap(), "{label}");
            assert!(document.body_hyperlinks(body(0)).is_empty(), "{label}");
            assert_eq!(document.paragraph_text(body(0)).unwrap(), "앞 링크글", "{label}");
            // Hangul 2024 gives the text its style's look back (12-14): no blue, no underline.
            let at = TextPosition { paragraph: body(0), byte: "앞 ".len() };
            assert_eq!(document.body_text_color_at(at).unwrap()[..3], [0, 0, 0], "{label}");
            assert_eq!(document.body_underline_at(at).unwrap(), crate::BodyUnderline::Off, "{label}");
            for format in saved_formats(label) {
                let encoded = document.encode(format).unwrap_or_else(|error| panic!("{label} → {format:?}: {error:?}"));
                let reopened = open_document(&encoded).unwrap();
                assert!(reopened.body_hyperlinks(body(0)).is_empty(), "{label} → {format:?}");
                assert_eq!(reopened.paragraph_text(body(0)).unwrap(), "앞 링크글", "{label} → {format:?}");
            }
        }
    }

    #[test]
    fn modify_refuses_what_the_dialog_cannot_store_and_leaves_the_document() {
        let mut document = open_document(HWPX).unwrap();
        let (_, link) = target(&document, 0, "앞 ".len());
        let (_, overlap) = target(&document, 2, document.paragraph_text(body(2)).unwrap().len());
        let (_, mark) = target(&document, 3, document.paragraph_text(body(3)).unwrap().len());
        let before = document.encode(DocumentFormat::Hwpx).unwrap();
        for (paragraph, control, data) in [
            (0, link, ModifyData::Hyperlink { text: " ".into(), uri: "https://example.org/".into() }),
            (0, link, ModifyData::Hyperlink { text: "글".into(), uri: "ftp://example.org/".into() }),
            (2, overlap, ModifyData::CharOverlap { chars: "1234567890".into(), shape: 1 }),
            (2, overlap, ModifyData::CharOverlap { chars: "12".into(), shape: 7 }),
            (3, mark, ModifyData::IndexMark { first: " ".into(), second: "둘".into() }),
            // A kind that is not the control's own.
            (3, mark, ModifyData::HiddenComment { text: "글".into() }),
        ] {
            assert!(document.set_modify_data(body(paragraph), control, &data).is_err(), "{data:?}");
        }
        assert_eq!(document.encode(DocumentFormat::Hwpx).unwrap(), before);
        assert_eq!(document.modify_data(body(0), link),
            Some(ModifyData::Hyperlink { text: "링크글".into(), uri: "https://example.com/a".into() }));
    }
}
