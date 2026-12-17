//! 고치기 (Ctrl+N,K) for the controls whose own data its dialog edits: 하이퍼링크, 누름틀, 글자
//! 겹치기, 색인 표시 and 숨은 설명.
//!
//! Hangul 2024 (12-14, a private COM instance, fixture `hangul-modify.*`): `ModifyCtrl` opens
//! 하이퍼링크 고치기 (고치기, 취소, 링크 지우기) and 필드 입력 고치기 (the 누름틀 tab alone, 고치기),
//! and reopens 글자 겹치기 and 색인 표시 with the control's values and 넣기, which changes that
//! control in place. 숨은 설명 opens its own text for editing. After `ModifyHyperlink` with a new
//! text and address the link kept its field ID and the first character's 글자 모양, and both
//! `Command` and `Path` named the new address.
//!
//! The other fields (12-14, same instance): a 날짜/시간 코드 opens the 날짜/시간 window with its
//! format's row chosen and 코드로 넣기 on (설정); 사용자 정보, 문서 요약 and 작성한 날짜 open
//! 필드 입력 고치기 with that one tab and its entry chosen (고치기); 파일 이름/경로 opens "파일 이름
//! 넣기" with its tab alone (고치기). Each changes the field's command, keeping its kind.
//!
//! 책갈피 (12-15, same way): a 책갈피 and a 블록 책갈피 both open "책갈피 이름 바꾸기" (새 책갈피
//! 이름, 확인, 취소). The name is kept as typed, spaces included; another bookmark's name is
//! refused; the rename is one undo step. HWPX keeps it in `hp:bookmark` or the 블록 책갈피's
//! `fieldBegin name`, HWP in the control's CTRL_DATA.

use ::rhwp::document_core::hyperlink::HyperlinkTarget;
use ::rhwp::model::control::{Control, Field, FieldType, Parameter};
use ::rhwp::model::document::Section;
use ::rhwp::model::paragraph::{LineSeg, Paragraph};
use ::rhwp::model::raw_provenance::record_digest;
use ::rhwp::DocumentCore;

use super::cross_reference::{give_id, Place};
use super::field_input::{hangul_field, valid_field_input};
use super::hidden_comment::{comment_objects, comment_paragraphs, comment_text, info_grew, set_comment_text};
use super::mail_merge::{merge_name, valid_merge_command};
use super::preservation::{copy_section_model, raw_section_can_rebuild};
use super::{body_paragraph, EngineDocument};
use crate::{BodyParagraph, EditDocumentError, FieldInput, ModifyData};

#[path = "modify_records.rs"]
mod records;

fn plain(text: &str, limit: usize) -> bool {
    text.chars().count() <= limit && !text.chars().any(char::is_control)
}

/// Whether `data` is something the dialog may store.
fn valid(data: &ModifyData) -> bool {
    match data {
        ModifyData::Hyperlink { uri, .. } if uri.is_empty() => true,
        ModifyData::Hyperlink { text, uri } => !text.trim().is_empty() && plain(text, 1024) && plain(uri, 2048),
        ModifyData::ClickHere { guide, memo, name, .. } => plain(guide, 256) && plain(memo, 1024) && plain(name, 64),
        ModifyData::CharOverlap { chars, shape, .. } => super::char_overlap::valid_overlap(chars, *shape),
        ModifyData::IndexMark { first, second } => !first.trim().is_empty() && plain(first, 256) && plain(second, 256),
        // What is typed is checked as it goes in; the lines already there stay as they are.
        ModifyData::HiddenComment { text, .. } => text.split('\n').all(|line| line.chars().count() <= 4096),
        ModifyData::Field { field, .. } => !matches!(field, FieldInput::ClickHere { .. }) && valid_field_input(field),
        ModifyData::MailMerge { name } => valid_merge_command(name),
        ModifyData::DateText { text } => !text.is_empty() && plain(text, 256),
        ModifyData::CrossReference { kind, content, target, shown, .. } => super::cross_reference::valid(*kind, *content, target, shown),
        // Hangul keeps the name as typed, spaces included; 확인 is off while it is empty (12-15).
        ModifyData::Bookmark { name, others } => !name.trim().is_empty() && plain(name, MAX_BOOKMARK_NAME) && !others.contains(name),
    }
}

/// The longest 책갈피 이름 Jueony stores, as its 책갈피 dialog takes.
const MAX_BOOKMARK_NAME: usize = 100;

/// A block bookmark (블록 책갈피) is a field; a bookmark at a point is its own control.
fn bookmark_name(control: &Control) -> Option<String> {
    match control {
        Control::Bookmark(bookmark) => Some(bookmark.name.clone()),
        Control::Field(field) if field.field_type == FieldType::Bookmark => {
            Some(field.ctrl_data_name.clone().filter(|name| !name.is_empty()).unwrap_or_else(|| field.command.clone()))
        }
        _ => None,
    }
}

/// Every bookmark name in the document, 책갈피 and 블록 책갈피 alike, in tables and other
/// stories too: Hangul checks a new name against them all.
fn bookmark_names(core: &DocumentCore) -> Vec<String> {
    let mut names: Vec<String> = core.get_bookmarks_native().ok()
        .and_then(|json| serde_json::from_str::<Vec<serde_json::Value>>(&json).ok())
        .unwrap_or_default()
        .iter()
        .filter_map(|item| item.get("name")?.as_str().map(str::to_owned))
        .collect();
    names.extend(core.collect_all_fields().iter().filter_map(|info| bookmark_name(&Control::Field(info.field.clone()))));
    names
}

/// The name a bookmark's HWP CTRL_DATA holds when it holds the name alone (Hangul writes the
/// parameter set's 10-byte head, the length and the name).
fn record_name(data: &[u8]) -> Option<String> {
    let length = usize::from(u16::from_le_bytes([*data.get(10)?, *data.get(11)?]));
    if data.len() != 12 + length * 2 {
        return None;
    }
    let units: Vec<u16> = data[12..].chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).collect();
    String::from_utf16(&units).ok()
}

/// A section's stored HWP records with the bookmark at body paragraph `paragraph`, control
/// `control`, named `old`, renamed `name`: only its CTRL_DATA record changes.
fn rename_in_records(raw: &[u8], paragraph: usize, control: usize, old: &str, name: &str) -> Option<Vec<u8>> {
    use ::rhwp::parser::{record::Record, tags};
    use ::rhwp::serializer::record_writer::write_records;
    let mut records = Record::read_all(raw).ok()?;
    if write_records(&records) != raw {
        return None;
    }
    let start = records.iter().enumerate()
        .filter(|(_, record)| record.level == 0 && record.tag_id == tags::HWPTAG_PARA_HEADER)
        .nth(paragraph)?.0;
    let end = records[start + 1..].iter().position(|record| record.level == 0).map_or(records.len(), |offset| start + 1 + offset);
    let header = (start + 1..end)
        .filter(|&index| records[index].level == 1 && records[index].tag_id == tags::HWPTAG_CTRL_HEADER)
        .nth(control)?;
    let id = u32::from_le_bytes(records[header].data.get(..4)?.try_into().ok()?);
    if id != tags::CTRL_BOOKMARK && id != tags::FIELD_BOOKMARK {
        return None;
    }
    let data = (header + 1..end).take_while(|&index| records[index].level > 1)
        .find(|&index| records[index].level == 2 && records[index].tag_id == tags::HWPTAG_CTRL_DATA)?;
    if record_name(&records[data].data).as_deref() != Some(old) {
        return None;
    }
    let mut renamed = Some(records[data].data.clone());
    rename_record(&mut renamed, name);
    let renamed = renamed?;
    if record_name(&renamed).as_deref() != Some(name) {
        return None;
    }
    records[data].size = renamed.len() as u32;
    records[data].data = renamed;
    Some(write_records(&records))
}

/// Section `section` as it is before an edit, when its stored HWP records cannot be written
/// again from the model (Hangul's own HWP): the edit then keeps them with `keep_stored`.
pub(super) fn stored_before(core: &DocumentCore, section: usize) -> Result<Option<Section>, EditDocumentError> {
    let original = core.document().sections.get(section).ok_or(EditDocumentError::InvalidRange)?;
    Ok((!raw_section_can_rebuild(original, &copy_section_model(original))).then(|| original.clone()))
}

/// After an edit, gives section `section` its stored records back with only what the edit
/// changed written into them, so that saving writes everything else as Hangul did. `gone`
/// names a control (paragraph, index) the edit took away. `false` when the changed records
/// are not ones the engine writes exactly; the section then stays as the edit left it.
pub(super) fn keep_stored(core: &mut DocumentCore, section: usize, before: &Section, gone: Option<(usize, usize)>) -> bool {
    keep_stored_records(core, section, before, |stored, before, after| records::rewrite_changed(stored, before, after, gone))
}

/// As [`keep_stored`] after an edit that put control (paragraph, index) `added` in.
pub(super) fn keep_stored_added(core: &mut DocumentCore, section: usize, before: &Section, added: (usize, usize)) -> bool {
    keep_stored_records(core, section, before, |stored, before, after| records::rewrite_added(stored, before, after, added))
}

fn keep_stored_records(
    core: &mut DocumentCore, section: usize, before: &Section,
    rewrite: impl FnOnce(&[u8], &[Paragraph], &[Paragraph]) -> Option<Vec<u8>>,
) -> bool {
    let Some(stored) = before.raw_stream.as_deref() else { return false };
    let Some(after) = core.document().sections.get(section) else { return false };
    if record_digest(&before.section_def) != record_digest(&after.section_def) {
        return false;
    }
    let Some(raw) = rewrite(stored, &before.paragraphs, &after.paragraphs) else { return false };
    let Some(section) = core.document_mut().sections.get_mut(section) else { return false };
    section.raw_stream = Some(raw);
    // The records and the model now say the same: saving writes the records.
    section.seal_raw_provenance();
    true
}

/// The other bookmarks' names, leaving out the one named `own` once.
fn other_bookmark_names(core: &DocumentCore, own: &str) -> Vec<String> {
    let mut names = bookmark_names(core);
    if let Some(index) = names.iter().position(|name| name == own) {
        names.remove(index);
    }
    names
}

/// A reference's target, kind and content from its command `?대상;종류;내용;…`, or
/// `경로?대상;…` for a target in another document (Hangul 2024 puts `\` before the path's `:`,
/// 12-17); the target then names the path, `?` and the target there.
pub(super) fn parse_reference(command: &str) -> Option<(String, u8, u8)> {
    let mut parts = command.split(';');
    let head = parts.next()?;
    let at = head.rfind('?')?;
    let path = head[..at].replace("\\:", ":");
    let target = if path.is_empty() { head[at + 1..].to_owned() } else { format!("{path}?{}", &head[at + 1..]) };
    let kind = parts.next()?.parse().ok()?;
    let content = parts.next()?.parse().ok()?;
    Some((target, kind, content))
}

/// Whether a reference's command `?대상;종류;내용;연결;열기;` asks for 하이퍼링크로 연결: Hangul
/// 2024 writes `1` there when it is on (12-17).
pub(super) fn reference_linked(command: &str) -> bool {
    command.split(';').nth(3) == Some("1")
}

/// A reference's 연결 문서 열기, the fifth part of its command: 0 현재 탭으로, 1 새 탭으로, 2 새
/// 창으로 (Hangul 2024, 12-18); anything else reads as 0.
pub(super) fn reference_open(command: &str) -> u8 {
    command.split(';').nth(4).and_then(|part| part.parse::<u8>().ok()).filter(|open| *open <= 2).unwrap_or(0)
}

/// The text a field shows: what lies between its two marks.
pub(super) fn field_text(paragraph: &Paragraph, control: usize) -> Option<String> {
    let range = paragraph.field_ranges.iter().find(|range| range.control_idx == control)?;
    Some(paragraph.text.chars().skip(range.start_char_idx).take(range.end_char_idx.checked_sub(range.start_char_idx)?).collect())
}

fn string_parameter<'a>(field: &'a Field, key: &str) -> Option<&'a str> {
    field.parameters.items.iter().find_map(|item| match item {
        Parameter::String { name: Some(name), value, .. } if name == key => Some(value.as_str()),
        _ => None,
    })
}

/// A 날짜/시간 코드, 사용자 정보, 문서 요약, 작성한 날짜 or 파일 이름/경로 field as 필드 입력 would
/// put it in, showing `shown`.
fn field_input(field: &Field, shown: String) -> Option<FieldInput> {
    let command = field.command.clone();
    let format = || string_parameter(field, "DateFormat").unwrap_or("").to_owned();
    Some(match field.field_type {
        FieldType::Date => FieldInput::Date { command, format: format(), shown },
        FieldType::DocDate => FieldInput::DocDate { command, format: format(), shown },
        FieldType::UserInfo => FieldInput::UserInfo { command, shown },
        FieldType::Summary => FieldInput::Summary { command, shown },
        FieldType::Path => FieldInput::Path { command, shown },
        _ => return None,
    })
}

/// The text a 메일 머지 표시 named `name` shows, as Hangul shows it.
fn merge_text(name: &str) -> String {
    format!("{{{{{name}}}}}")
}

/// The field's command and parameters for `data`, as Hangul writes them; its kind, ID, the
/// stored `Prop` and the other properties stay. `editable` is 양식 모드에서 편집 가능.
fn rewrite_field(field: &mut Field, data: &ModifyData) -> Result<(), EditDocumentError> {
    let prop = field.parameters.items.iter().find_map(|item| match item {
        Parameter::Integer { name: Some(name), value } if name == "Prop" => Some(*value),
        _ => None,
    });
    match data {
        ModifyData::Field { field: input, editable } => {
            let (_, _, command, mut parameters) = hangul_field(input).ok_or(EditDocumentError::InvalidRange)?;
            if let Some(prop) = prop {
                for item in &mut parameters.items {
                    if let Parameter::Integer { name: Some(name), value } = item {
                        if name == "Prop" {
                            *value = prop;
                        }
                    }
                }
            }
            field.command = command;
            field.parameters = parameters;
            field.properties = (field.properties & !1) | u32::from(*editable);
        }
        ModifyData::MailMerge { name } => {
            // A name typed on 필드 만들기 is Hangul's USER_DEFINE field, a field from the 주소록 list its
            // WAB field; the HWP keeps only the command.
            let mut parameters = super::mail_merge::hangul_parameters(name);
            if field.parameters.items.is_empty() {
                parameters.items.clear();
            }
            field.command = name.clone();
            field.parameters = parameters;
        }
        ModifyData::CrossReference { kind, content, target, link, open, .. } => {
            // What follows the content in Hangul's command stays, but for 하이퍼링크로 연결 and
            // 연결 문서 열기 (its first two parts).
            let mut tail: Vec<&str> = field.command.split(';').skip(3).collect();
            if tail.len() < 2 {
                tail = vec!["0", "0", ""];
            }
            let was_linked = tail[0] == "1";
            let was_open = reference_open(&field.command);
            let open = (*open).min(2);
            tail[0] = if *link { "1" } else { "0" };
            let open_text = open.to_string();
            if was_open != open {
                tail[1] = &open_text;
            }
            let tail = tail.join(";");
            field.command = super::cross_reference::command(*kind, *content, target, &tail);
            for item in &mut field.parameters.items {
                match item {
                    Parameter::Boolean { name: Some(name), value, lexical } if name == "RefHyperLink" && was_linked != *link => {
                        *value = *link;
                        *lexical = Some(link.to_string());
                    }
                    Parameter::String { name: Some(name), value, .. } if name == "RefOpenType" && was_open != open => {
                        *value = super::cross_reference::OPEN_TYPES[usize::from(open)].to_owned();
                    }
                    _ => {}
                }
            }
            let values = super::cross_reference::named_values(*kind, *content, target, &field.command);
            // HWP keeps the command alone; HWPX's parameters name the same.
            if !field.parameters.items.is_empty() {
                for (key, wanted) in values {
                    let found = field.parameters.items.iter_mut().find_map(|item| match item {
                        Parameter::String { name: Some(name), value, .. } if name == key => Some(value),
                        _ => None,
                    });
                    match found {
                        Some(value) => *value = wanted,
                        None => field.parameters.items.push(Parameter::String { name: Some(key.to_owned()), value: wanted, preserve_space: false }),
                    }
                }
            }
        }
        _ => return Err(EditDocumentError::InvalidRange),
    }
    field.raw_parameters_xml = None;
    Ok(())
}

/// The letters of a 글자 겹치기 as the dialog shows them. Hangul's HWP keeps them as its own
/// symbol codes (the fixture's "12" is U+F0289 U+F0294 there, plain "12" in HWPX); codes the
/// engine cannot read as letters stay as they are.
fn overlap_text(chars: &[char]) -> String {
    // A number of two or three digits is kept as one positioned code for each digit (12-15).
    if let Some(number) = ::rhwp::renderer::composer::decode_pua_overlap_number(chars) {
        return number;
    }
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
        Control::CharOverlap(overlap) => ModifyData::CharOverlap {
            chars: overlap_text(&overlap.chars), shape: overlap.border_type, size: overlap.inner_char_size, inside: overlap.expansion == 1,
        },
        Control::IndexMark(mark) => ModifyData::IndexMark { first: mark.first_key.clone(), second: mark.second_key.clone() },
        // The comment's text alone is shown; the tables and objects in it are counted and kept.
        Control::HiddenComment(comment) => {
            ModifyData::HiddenComment { text: comment_text(&comment.paragraphs), objects: comment_objects(&comment.paragraphs) }
        }
        Control::Field(field) if field.field_type == FieldType::MailMerge => ModifyData::MailMerge { name: field.command.clone() },
        control @ (Control::Bookmark(_) | Control::Field(Field { field_type: FieldType::Bookmark, .. })) => {
            let name = bookmark_name(control)?;
            ModifyData::Bookmark { others: other_bookmark_names(core, &name), name }
        }
        Control::Field(field) if field.field_type == FieldType::CrossRef => {
            let (target, kind, content) = parse_reference(&field.command)?;
            ModifyData::CrossReference {
                kind, content, target, shown: field_text(paragraph, control)?, link: reference_linked(&field.command), open: reference_open(&field.command),
            }
        }
        Control::Field(field) => ModifyData::Field {
            field: field_input(field, field_text(paragraph, control)?)?,
            editable: field.is_editable_in_form(),
        },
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
        // An empty 누름틀 shows its guide between its marks in HWP; that text follows the guide.
        if let Some(residue) = field.guide_residue.as_mut() {
            residue.text = guide.to_owned();
        }
        if guide.is_empty() {
            field.guide_residue = None;
        }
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

fn write(paragraph: &mut Paragraph, control: usize, data: &ModifyData) -> Result<(), EditDocumentError> {
    let record = paragraph.ctrl_data_records.get_mut(control);
    match (paragraph.controls.get_mut(control), data) {
        (Some(Control::Field(field)), ModifyData::ClickHere { guide, memo, name, editable }) if field.field_type == FieldType::ClickHere => {
            set_click_here(field, record, guide, memo, name, *editable);
        }
        (Some(Control::CharOverlap(overlap)), ModifyData::CharOverlap { chars, shape, size, inside }) => {
            // Letters that read the same keep the codes the file stored them in.
            if overlap_text(&overlap.chars) != *chars {
                overlap.chars = chars.chars().collect();
            }
            overlap.border_type = *shape;
            overlap.inner_char_size = *size;
            overlap.expansion = u8::from(*inside);
        }
        (Some(Control::IndexMark(mark)), ModifyData::IndexMark { first, second }) => {
            mark.first_key = first.clone();
            mark.second_key = second.clone();
        }
        // The comment's own paragraphs take the change, with their 글자 모양, 문단 모양 and objects.
        (Some(Control::HiddenComment(comment)), ModifyData::HiddenComment { text, .. }) => {
            set_comment_text(&mut comment.paragraphs, text)?;
        }
        // Both formats keep the name alone: HWP in the control's CTRL_DATA (the header Hangul
        // wrote stays), HWPX in `hp:bookmark` or the field's `name`.
        (Some(Control::Bookmark(bookmark)), ModifyData::Bookmark { name, .. }) => {
            bookmark.name = name.clone();
            if let Some(record) = record {
                rename_record(record, name);
            }
        }
        (Some(Control::Field(field)), ModifyData::Bookmark { name, .. }) if field.field_type == FieldType::Bookmark => {
            // Hangul writes no command for it; one that held the old name follows it.
            if field.ctrl_data_name.as_deref().is_none_or(|old| old == field.command) && !field.command.is_empty() {
                field.command = name.clone();
            }
            field.ctrl_data_name = Some(name.clone());
            if let Some(record) = record {
                rename_record(record, name);
            }
        }
        _ => return Err(EditDocumentError::InvalidRange),
    }
    Ok(())
}

fn shown_text(input: &FieldInput) -> &str {
    match input {
        FieldInput::UserInfo { shown, .. } | FieldInput::Summary { shown, .. } | FieldInput::DocDate { shown, .. }
        | FieldInput::Date { shown, .. } | FieldInput::Path { shown, .. } => shown,
        FieldInput::ClickHere { .. } => "",
    }
}

impl EngineDocument {
    /// A field's new command and the text it shows, as one edit.
    /// `give` names a 상호 참조 target without an ID yet and the ID it gets in the same edit.
    fn set_field(&mut self, target: BodyParagraph, control: usize, data: &ModifyData, give: Option<(Place, u32)>) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let paragraph = body_paragraph(&self.core, target).ok_or(InvalidRange)?;
        let Some(Control::Field(field)) = paragraph.controls.get(control) else { return Err(InvalidRange) };
        let (field_id, properties) = (field.field_id, field.properties);
        let shown_now = field_text(paragraph, control).ok_or(InvalidRange)?;
        let shown = match data {
            ModifyData::Field { field, .. } => shown_text(field).to_owned(),
            ModifyData::MailMerge { name } => merge_text(merge_name(name)),
            ModifyData::CrossReference { shown, .. } => shown.clone(),
            _ => return Err(InvalidRange),
        };
        // Hangul's own HWP sections keep their stored records but for what this edit changes.
        let mut kept: Vec<(usize, Section)> = Vec::new();
        for section in [Some(target.section), give.map(|(place, _)| place.section())].into_iter().flatten() {
            if kept.iter().all(|(index, _)| *index != section) {
                kept.extend(stored_before(&self.core, section)?.map(|before| (section, before)));
            }
        }
        // The engine finds a field by its ID; it must name this field alone.
        let found = self.core.collect_all_fields();
        let mut same = found.iter().filter(|info| info.field.field_id == field_id);
        let alone = same.next().is_some_and(|info| {
            info.location.section_index == target.section && info.location.para_index == target.paragraph
                && info.location.nested_path.is_empty()
        }) && same.next().is_none();
        self.atomic_edit(|core| {
            if shown != shown_now {
                if !alone {
                    return Err(UnsupportedContent);
                }
                core.set_field_value_by_id(field_id, &shown).map_err(|_| UnsupportedContent)?;
            }
            let mut staged = core.document().clone();
            let section = staged.sections.get_mut(target.section).ok_or(EditFailed)?;
            let Some(Control::Field(field)) = section.paragraphs.get_mut(target.paragraph).and_then(|paragraph| paragraph.controls.get_mut(control)) else {
                return Err(EditFailed);
            };
            // Writing the text marks the field filled; 고치기 changes only what the dialog shows.
            field.properties = properties;
            rewrite_field(field, data)?;
            section.raw_stream = None;
            if let Some((place, id)) = give {
                give_id(&mut staged, place, id)?;
                staged.sections.get_mut(place.section()).ok_or(EditFailed)?.raw_stream = None;
            }
            core.set_document(staged);
            for (section, before) in &kept {
                if !keep_stored(core, *section, before, None) {
                    return Err(UnsupportedContent);
                }
            }
            (read(core, target, control).as_ref() == Some(data)).then_some(()).ok_or(EditFailed)
        })?;
        Ok(true)
    }

    /// 문자열로 넣기 on a 날짜/시간 코드: the field and its text go, and `text` goes in where it
    /// was, as one edit.
    fn date_code_to_text(&mut self, target: BodyParagraph, control: usize, text: &str) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let paragraph = body_paragraph(&self.core, target).ok_or(InvalidRange)?;
        let start = paragraph.field_ranges.iter().find(|range| range.control_idx == control).ok_or(InvalidRange)?.start_char_idx;
        let fields = paragraph.field_ranges.len();
        let kept = stored_before(&self.core, target.section)?;
        self.atomic_edit(|core| {
            // The engine takes away 누름틀 only; the code becomes one for that step.
            let mut staged = core.document().clone();
            let section = staged.sections.get_mut(target.section).ok_or(EditFailed)?;
            let Some(Control::Field(field)) = section.paragraphs.get_mut(target.paragraph).and_then(|paragraph| paragraph.controls.get_mut(control)) else {
                return Err(EditFailed);
            };
            field.field_type = FieldType::ClickHere;
            section.raw_stream = None;
            core.set_document(staged);
            core.remove_field_at(target.section, target.paragraph, start).map_err(|_| UnsupportedContent)?;
            core.insert_text_native(target.section, target.paragraph, start, text).map_err(|_| UnsupportedContent)?;
            if let Some(before) = &kept {
                if !keep_stored(core, target.section, before, Some((target.paragraph, control))) {
                    return Err(UnsupportedContent);
                }
            }
            let paragraph = body_paragraph(core, target).ok_or(EditFailed)?;
            let placed: String = paragraph.text.chars().skip(start).take(text.chars().count()).collect();
            (placed == text && paragraph.field_ranges.len() + 1 == fields).then_some(()).ok_or(EditFailed)
        })?;
        Ok(true)
    }

    pub(crate) fn modify_data(&self, target: BodyParagraph, control: usize) -> Option<ModifyData> {
        read(&self.core, target, control)
    }

    /// A 색인 표시 or 숨은 설명 taken away, the text staying, as one edit.
    pub(crate) fn delete_marked_control(&mut self, target: BodyParagraph, control: usize) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let paragraph = body_paragraph(&self.core, target).ok_or(InvalidRange)?;
        if !matches!(paragraph.controls.get(control), Some(Control::IndexMark(_) | Control::HiddenComment(_))) {
            return Err(InvalidRange);
        }
        let (text, count) = (paragraph.text.clone(), paragraph.controls.len());
        let kept = stored_before(&self.core, target.section)?;
        let links = super::control_codes::field_ids(&self.core, target);
        self.atomic_edit(|core| {
            core.delete_control_native(target.section, target.paragraph, control).map_err(|_| UnsupportedContent)?;
            super::control_codes::repoint_field_ranges(core, target, &links)?;
            if let Some(before) = &kept {
                if !keep_stored(core, target.section, before, Some((target.paragraph, control))) {
                    return Err(UnsupportedContent);
                }
            }
            let paragraph = body_paragraph(core, target).ok_or(EditFailed)?;
            (paragraph.text == text && paragraph.controls.len() + 1 == count).then_some(()).ok_or(EditFailed)
        })
    }

    /// Closing 숨은 설명's editing screen: the comment that is control `control` of `target`
    /// takes the paragraphs of `story` (from `hidden_comment_story`, edited there), with their
    /// 글자·문단 모양, tables and pictures, as one edit. In Hangul's own HWP only the records of
    /// the comment's paragraph change.
    pub(crate) fn set_hidden_comment_story(&mut self, target: BodyParagraph, control: usize, story: &[u8]) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        comment_paragraphs(&self.core, target, control)?;
        let (paragraphs, merged) = self.story_paragraphs(target.section, story)?;
        let original = self.core.document().sections.get(target.section).ok_or(InvalidRange)?;
        let rebuilds = raw_section_can_rebuild(original, &copy_section_model(original));
        let mut staged = self.core.document().clone();
        // The document info changes only when the screen used a look the document lacked.
        if info_grew(&staged.doc_info, &merged.doc_info) || staged.bin_data_content.len() != merged.bin_data_content.len() {
            staged.doc_info = merged.doc_info;
            staged.bin_data_content = merged.bin_data_content;
        }
        let section = staged.sections.get_mut(target.section).ok_or(InvalidRange)?;
        let Some(Control::HiddenComment(comment)) = section.paragraphs.get_mut(target.paragraph).and_then(|paragraph| paragraph.controls.get_mut(control)) else {
            return Err(InvalidRange);
        };
        comment.paragraphs = paragraphs;
        section.raw_stream = if rebuilds {
            None
        } else {
            let stored = original.raw_stream.as_deref().ok_or(UnsupportedContent)?;
            Some(records::rewrite_changed(stored, &original.paragraphs, &section.paragraphs, None).ok_or(UnsupportedContent)?)
        };
        self.atomic_edit(|core| {
            core.set_document(staged);
            if !rebuilds {
                core.document_mut().sections.get_mut(target.section).ok_or(EditFailed)?.seal_raw_provenance();
            }
            comment_paragraphs(core, target, control).map(|_| ())
        })
    }

    pub(crate) fn set_modify_data(&mut self, target: BodyParagraph, control: usize, data: &ModifyData) -> Result<bool, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, UnsupportedContent};
        let current = self.modify_data(target, control).ok_or(InvalidRange)?;
        // The other names are the document's own, whatever the caller held.
        let checked;
        let data = match (&current, data) {
            (ModifyData::Bookmark { others, .. }, ModifyData::Bookmark { name, .. }) => {
                checked = ModifyData::Bookmark { name: name.clone(), others: others.clone() };
                &checked
            }
            // So is the number of objects the comment holds.
            (ModifyData::HiddenComment { objects, .. }, ModifyData::HiddenComment { text, .. }) => {
                checked = ModifyData::HiddenComment { text: text.clone(), objects: *objects };
                &checked
            }
            _ => data,
        };
        if let (ModifyData::Field { field: FieldInput::Date { .. }, .. }, ModifyData::DateText { text }) = (&current, data) {
            if !valid(data) {
                return Err(InvalidRange);
            }
            return self.date_code_to_text(target, control, text);
        }
        if std::mem::discriminant(&current) != std::mem::discriminant(data) || !valid(data) {
            return Err(InvalidRange);
        }
        if current == *data {
            return Ok(false);
        }
        if let (ModifyData::Field { field: old, .. }, ModifyData::Field { field: new, .. }) = (&current, data) {
            // 고치기 shows the field's own tab alone: its kind stays.
            if std::mem::discriminant(old) != std::mem::discriminant(new) {
                return Err(InvalidRange);
            }
        }
        if let (ModifyData::CrossReference { kind: was, target: old, .. }, ModifyData::CrossReference { kind, target: new, .. }) = (&current, data) {
            // A target that is not listed (a table in a cell, say) can keep its reference.
            let give = self.reference_target_id(*kind, new, was == kind && old == new)?;
            return self.set_field(target, control, data, give);
        }
        if matches!(data, ModifyData::Field { .. } | ModifyData::MailMerge { .. }) {
            return self.set_field(target, control, data, None);
        }
        if let (ModifyData::Hyperlink { text: old_text, uri: old_uri }, ModifyData::Hyperlink { text, uri }) = (&current, data) {
            let Some(Control::Field(field)) = body_paragraph(&self.core, target).and_then(|paragraph| paragraph.controls.get(control)) else {
                return Err(InvalidRange);
            };
            let field_id = field.field_id;
            let link = HyperlinkTarget::body(target.section, target.paragraph);
            // In Hangul's own HWP section the stored records stay but for the link's paragraph,
            // where the engine writes that paragraph as stored; otherwise the model is written.
            let kept = stored_before(&self.core, target.section)?;
            if uri.is_empty() {
                // 링크 지우기: the link goes and its text takes the paragraph style's look back,
                // keeping the link's size, as Hangul 2024 does (12-14).
                let before = self.body_hyperlinks(target).len();
                self.atomic_edit(|core| {
                    core.remove_hyperlink_plain_native(&link, field_id).map_err(|_| UnsupportedContent)?;
                    if let Some(before) = &kept {
                        keep_stored(core, target.section, before, Some((target.paragraph, control)));
                    }
                    Ok(())
                })?;
                return (self.body_hyperlinks(target).len() + 1 == before).then_some(true).ok_or(EditFailed);
            }
            let command = super::hyperlinks::link_command(uri)?;
            // The address and the shown text change in one step, as Hangul's 고치기 does.
            self.atomic_edit(|core| {
                if uri != old_uri {
                    super::link_places::claim_link_target(core, &command)?;
                    core.set_hyperlink_command_native(&link, field_id, &command).map_err(|_| UnsupportedContent)?;
                }
                if text != old_text {
                    core.replace_hyperlink_text_native(&link, field_id, text).map_err(|_| UnsupportedContent)?;
                }
                if let Some(before) = &kept {
                    keep_stored(core, target.section, before, None);
                }
                (read(core, target, control).as_ref() == Some(data)).then_some(()).ok_or(EditFailed)
            })?;
            return Ok(true);
        }
        let original = self.core.document().sections.get(target.section).ok_or(InvalidRange)?;
        let rebuilds = raw_section_can_rebuild(original, &copy_section_model(original));
        let mut staged = self.core.document().clone();
        let section = staged.sections.get_mut(target.section).ok_or(InvalidRange)?;
        write(section.paragraphs.get_mut(target.paragraph).ok_or(InvalidRange)?, control, data)?;
        // In a section the engine cannot write again byte for byte (Hangul's own HWP) only the
        // control's stored records change: a bookmark's CTRL_DATA, or what the engine writes for
        // the control exactly as stored. Everything else stays as Hangul wrote it.
        section.raw_stream = if rebuilds {
            None
        } else {
            let stored = original.raw_stream.as_deref().ok_or(UnsupportedContent)?;
            let renamed = match (&current, data) {
                (ModifyData::Bookmark { name: old, .. }, ModifyData::Bookmark { name, .. }) => {
                    rename_in_records(stored, target.paragraph, control, old, name)
                }
                _ => None,
            };
            Some(renamed.or_else(|| records::rewrite_changed(stored, &original.paragraphs, &section.paragraphs, None)).ok_or(UnsupportedContent)?)
        };
        self.atomic_edit(|core| {
            core.set_document(staged);
            if !rebuilds {
                // The records and the model say the same again: saving writes the records.
                core.document_mut().sections.get_mut(target.section).ok_or(EditFailed)?.seal_raw_provenance();
            }
            (read(core, target, control).as_ref() == Some(data)).then_some(()).ok_or(EditFailed)
        })?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use crate::{open_document, BodyParagraph, DocumentFormat, FieldInput, ModifyData, ModifyKind, TextPosition};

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
            // Hangul's HWP keeps the digits as its own positioned codes; both read as "12".
            assert_eq!(document.modify_data(body(2), control),
                Some(ModifyData::CharOverlap { chars: "12".into(), shape: 1, size: -3, inside: false }), "{label}");
            let (kind, control) = target(&document, 3, end(3));
            assert_eq!(kind, ModifyKind::IndexMark, "{label}");
            assert_eq!(document.modify_data(body(3), control),
                Some(ModifyData::IndexMark { first: "첫낱말".into(), second: "둘낱말".into() }), "{label}");
            let (kind, control) = target(&document, 4, end(4));
            assert_eq!(kind, ModifyKind::HiddenComment, "{label}");
            assert_eq!(document.modify_data(body(4), control), Some(ModifyData::HiddenComment { text: "숨은글".into(), objects: 0 }), "{label}");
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
                (2, overlap, ModifyData::CharOverlap { chars: "34".into(), shape: 12, size: 2, inside: true }),
                (3, mark, ModifyData::IndexMark { first: "고친낱말".into(), second: String::new() }),
                (4, comment, ModifyData::HiddenComment { text: "첫 줄\n둘째 줄".into(), objects: 0 }),
            ];
            // In Hangul's HWP all five change in the stored records: the engine writes a 색인
            // 표시's last four bytes and a 숨은 설명's list header as Hangul stored them (12-16).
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
            (2, overlap, ModifyData::CharOverlap { chars: "1234567890".into(), shape: 1, size: -3, inside: false }),
            (2, overlap, ModifyData::CharOverlap { chars: "1 2".into(), shape: 1, size: -3, inside: false }),
            (2, overlap, ModifyData::CharOverlap { chars: "12".into(), shape: 14, size: -3, inside: false }),
            (3, mark, ModifyData::IndexMark { first: " ".into(), second: "둘".into() }),
            // A kind that is not the control's own.
            (3, mark, ModifyData::HiddenComment { text: "글".into(), objects: 0 }),
        ] {
            assert!(document.set_modify_data(body(paragraph), control, &data).is_err(), "{data:?}");
        }
        assert_eq!(document.encode(DocumentFormat::Hwpx).unwrap(), before);
        assert_eq!(document.modify_data(body(0), link),
            Some(ModifyData::Hyperlink { text: "링크글".into(), uri: "https://example.com/a".into() }));
    }

    const FIELDS_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-modify-fields.hwp");
    const FIELDS_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-modify-fields.hwpx");

    /// The fixture Hangul 2024 saved (12-14): 날짜 [날짜/시간 코드], 요약 [문서 요약 `$title`],
    /// 경로 [파일 이름 `$F`], 책갈피[갈피1], 참조 [상호 참조: 갈피1's page], 머지 [메일 머지 표시
    /// 이름, from the 주소록 list].
    #[test]
    fn modify_reads_hangul_s_other_fields_in_both_formats() {
        for (label, bytes) in [("hwp", FIELDS_HWP), ("hwpx", FIELDS_HWPX)] {
            let document = open_document(bytes).unwrap();
            let (kind, date) = target(&document, 0, "날짜 ".len());
            assert_eq!(kind, ModifyKind::FieldInput, "{label}");
            let Some(ModifyData::Field { field: FieldInput::Date { command, .. }, .. }) = document.modify_data(body(0), date) else { panic!("{label}") };
            assert_eq!(command, r"\:1년 2월 3일;0;", "{label}");
            let (kind, summary) = target(&document, 1, "요약 ".len());
            assert_eq!(kind, ModifyKind::FieldInput, "{label}");
            assert!(matches!(document.modify_data(body(1), summary),
                Some(ModifyData::Field { field: FieldInput::Summary { command, .. }, editable: true }) if command == "$title"), "{label}");
            let (_, path) = target(&document, 2, "경로 ".len());
            assert!(matches!(document.modify_data(body(2), path),
                Some(ModifyData::Field { field: FieldInput::Path { command, .. }, editable: true }) if command == "$F"), "{label}");
            let (kind, reference) = target(&document, 4, "참조 ".len());
            assert_eq!(kind, ModifyKind::CrossReference, "{label}");
            assert_eq!(document.modify_data(body(4), reference),
                Some(ModifyData::CrossReference { kind: 6, content: 0, target: "갈피1".into(), shown: "1".into(), link: false, open: 0 }), "{label}");
            let (kind, merge) = target(&document, 5, "머지 ".len());
            assert_eq!(kind, ModifyKind::MailMerge, "{label}");
            let Some(ModifyData::MailMerge { name }) = document.modify_data(body(5), merge) else { panic!("{label}") };
            // Hangul's 주소록 field: its label, a line break and the address book property.
            assert_eq!(name.lines().collect::<Vec<_>>(), ["이름", "GIVEN_NAME"], "{label} {name:?}");
            // From after a field Hangul opens nothing, and nothing from the next paragraph either.
            let end = |paragraph: usize| document.paragraph_text(body(paragraph)).unwrap().len();
            assert_eq!(document.modify_target(TextPosition { paragraph: body(0), byte: end(0) }), None, "{label}");
            assert_eq!(document.modify_target(TextPosition { paragraph: body(1), byte: 0 }), None, "{label}");
        }
    }

    #[test]
    fn modify_changes_hangul_s_other_fields_in_place_and_keeps_them_through_saving() {
        for (label, bytes) in [("hwp", FIELDS_HWP), ("hwpx", FIELDS_HWPX)] {
            let mut document = open_document(bytes).unwrap();
            let control = |document: &crate::Document, paragraph: usize, caret: usize| target(document, paragraph, caret).1;
            let date = control(&document, 0, "날짜 ".len());
            let summary = control(&document, 1, "요약 ".len());
            let path = control(&document, 2, "경로 ".len());
            let reference = control(&document, 4, "참조 ".len());
            let merge = control(&document, 5, "머지 ".len());
            let wanted = [
                (0, date, ModifyData::Field {
                    field: FieldInput::Date { command: r"\:1. 2. 3.;0;".into(), format: "YYYY. M. D.".into(), shown: "2026. 12. 14.".into() },
                    editable: false,
                }, "날짜 2026. 12. 14. 끝"),
                (1, summary, ModifyData::Field { field: FieldInput::Summary { command: "$author".into(), shown: String::new() }, editable: true }, "요약  끝"),
                (2, path, ModifyData::Field { field: FieldInput::Path { command: "$P$F".into(), shown: r"C:\문서\가.hwpx".into() }, editable: false }, r"경로 C:\문서\가.hwpx 끝"),
                (4, reference, ModifyData::CrossReference { kind: 6, content: 1, target: "갈피1".into(), shown: "갈피1".into(), link: false, open: 0 }, "참조 갈피1 끝"),
                (5, merge, ModifyData::MailMerge { name: "성명".into() }, "머지 {{성명}} 끝"),
            ];
            for (paragraph, control, data, text) in &wanted {
                assert!(document.set_modify_data(body(*paragraph), *control, data).unwrap(), "{label} {data:?}");
                assert!(!document.set_modify_data(body(*paragraph), *control, data).unwrap(), "{label} {data:?}");
                assert_eq!(document.paragraph_text(body(*paragraph)).unwrap(), *text, "{label}");
                assert_eq!(document.modify_data(body(*paragraph), *control).as_ref(), Some(data), "{label}");
            }
            for format in saved_formats(label) {
                let encoded = document.encode(format).unwrap_or_else(|error| panic!("{label} → {format:?}: {error:?}"));
                let reopened = open_document(&encoded).unwrap();
                for (paragraph, control, data, text) in &wanted {
                    assert_eq!(reopened.paragraph_text(body(*paragraph)).unwrap(), *text, "{label} → {format:?}");
                    let read = reopened.modify_data(body(*paragraph), *control);
                    match (data, &read) {
                        // HWP keeps a field's command alone, not the 날짜 형식 named beside it.
                        (ModifyData::Field { field: FieldInput::Date { command, shown, .. }, .. },
                            Some(ModifyData::Field { field: FieldInput::Date { command: got, shown: seen, .. }, .. })) => {
                            assert_eq!((got, seen), (command, shown), "{label} → {format:?}");
                        }
                        _ => assert_eq!(read.as_ref(), Some(data), "{label} → {format:?}"),
                    }
                }
            }
        }
    }

    /// 메일 머지 필드 넣기 opened by 고치기 on Hangul's 주소록 field (12-15): another 주소록 field keeps
    /// it a WAB field showing the new label; a typed name makes it a 필드 만들기 field.
    #[test]
    fn modify_changes_an_address_book_field_to_another_or_to_a_made_field() {
        let mut document = open_document(FIELDS_HWPX).unwrap();
        let (_, merge) = target(&document, 5, "머지 ".len());
        for (data, text) in [
            (ModifyData::MailMerge { name: "성\nSURNAME".into() }, "머지 {{성}} 끝"),
            (ModifyData::MailMerge { name: "직접".into() }, "머지 {{직접}} 끝"),
            (ModifyData::MailMerge { name: "회사_전화\nBUSINESS_TELEPHONE_NUMBER".into() }, "머지 {{회사_전화}} 끝"),
        ] {
            assert!(document.set_modify_data(body(5), merge, &data).unwrap(), "{data:?}");
            assert_eq!(document.paragraph_text(body(5)).unwrap(), text);
            for format in saved_formats("hwpx") {
                let reopened = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(reopened.paragraph_text(body(5)).unwrap(), text, "{format:?}");
                let Some(ModifyData::MailMerge { name }) = reopened.modify_data(body(5), merge) else { panic!("{format:?}") };
                let ModifyData::MailMerge { name: wanted } = &data else { unreachable!() };
                assert_eq!(name.lines().collect::<Vec<_>>(), wanted.lines().collect::<Vec<_>>(), "{format:?}");
            }
        }
        // Not one of the list's own pairs.
        assert!(document.set_modify_data(body(5), merge, &ModifyData::MailMerge { name: "성\nGIVEN_NAME".into() }).is_err());
    }

    /// The 날짜/시간 window's 문자열로 넣기 on a date code: the code goes and its date stays as text
    /// (Hangul 2024, 12-14).
    #[test]
    fn modify_leaves_a_date_code_s_date_as_plain_text() {
        for (label, bytes) in [("hwp", FIELDS_HWP), ("hwpx", FIELDS_HWPX)] {
            let mut document = open_document(bytes).unwrap();
            let (_, date) = target(&document, 0, "날짜 ".len());
            let text = ModifyData::DateText { text: "2026. 12. 14.".into() };
            assert!(document.set_modify_data(body(0), date, &text).unwrap(), "{label}");
            assert_eq!(document.paragraph_text(body(0)).unwrap(), "날짜 2026. 12. 14. 끝", "{label}");
            assert_eq!(document.modify_target(TextPosition { paragraph: body(0), byte: "날짜 ".len() }), None, "{label}: no code left");
            for format in saved_formats(label) {
                let reopened = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(reopened.paragraph_text(body(0)).unwrap(), "날짜 2026. 12. 14. 끝", "{label} → {format:?}");
                assert_eq!(reopened.modify_target(TextPosition { paragraph: body(0), byte: 0 }), None, "{label} → {format:?}");
            }
        }
    }

    /// The first section's stored HWP records, a list a body paragraph: (tag, level, data).
    fn stored(document: &crate::Document) -> Vec<Vec<(u16, u16, Vec<u8>)>> {
        let raw = document.inner.core.document().sections[0].raw_stream.as_deref().expect("stored records");
        let mut paragraphs: Vec<Vec<(u16, u16, Vec<u8>)>> = Vec::new();
        for record in ::rhwp::parser::record::Record::read_all(raw).unwrap() {
            if record.level == 0 {
                paragraphs.push(Vec::new());
            }
            paragraphs.last_mut().unwrap().push((record.tag_id, record.level, record.data));
        }
        paragraphs
    }

    /// The level-1 CTRL_HEADER records of a stored paragraph.
    fn control_headers(paragraph: &[(u16, u16, Vec<u8>)]) -> Vec<&[u8]> {
        paragraph.iter().filter(|(tag, level, _)| *tag == ::rhwp::parser::tags::HWPTAG_CTRL_HEADER && *level == 1)
            .map(|(_, _, data)| data.as_slice()).collect()
    }

    /// Hangul's HWP section here does not come back byte for byte from the engine's model, so
    /// writing it again from the model could lose what the engine does not hold. 고치기 writes
    /// only the field's paragraph into the stored records; saving writes those records, and
    /// one undo brings the file back byte for byte.
    #[test]
    fn modify_keeps_hangul_s_stored_hwp_records_but_for_the_field_s_paragraph() {
        use ::rhwp::parser::{record::Record, tags};
        // The 책갈피 paragraph's line record gets a flag the engine's model does not hold, as
        // a part of Hangul's file the engine cannot write again would be.
        let odd = || {
            let mut document = open_document(FIELDS_HWP).unwrap();
            let section = &mut document.inner.core.document_mut().sections[0];
            let mut records = Record::read_all(section.raw_stream.as_deref().unwrap()).unwrap();
            let line = records.iter().enumerate().filter(|(_, record)| record.level == 1 && record.tag_id == tags::HWPTAG_PARA_LINE_SEG)
                .nth(3).unwrap().0;
            *records[line].data.last_mut().unwrap() ^= 0x40;
            section.raw_stream = Some(::rhwp::serializer::record_writer::write_records(&records));
            section.seal_raw_provenance();
            assert!(!super::raw_section_can_rebuild(section, &super::copy_section_model(section)));
            document
        };
        let original = odd().encode(DocumentFormat::Hwp).unwrap();
        assert_ne!(stored(&odd())[3], stored(&open_document(FIELDS_HWP).unwrap())[3]);
        assert_eq!(stored(&open_document(&original).unwrap()), stored(&odd()), "the odd record is saved");
        let cases = [
            (0, "날짜 ", ModifyData::Field {
                field: FieldInput::Date { command: r"\:1. 2. 3.;0;".into(), format: "YYYY. M. D.".into(), shown: "2026. 12. 14.".into() },
                editable: false,
            }, "날짜 2026. 12. 14. 끝", 0),
            (0, "날짜 ", ModifyData::DateText { text: "2026. 12. 14.".into() }, "날짜 2026. 12. 14. 끝", 1),
            (1, "요약 ", ModifyData::Field { field: FieldInput::Summary { command: "$author".into(), shown: "지은이".into() }, editable: true }, "요약 지은이 끝", 0),
            (2, "경로 ", ModifyData::Field { field: FieldInput::Path { command: "$P$F".into(), shown: r"C:\문서\가.hwp".into() }, editable: false }, r"경로 C:\문서\가.hwp 끝", 0),
            (4, "참조 ", ModifyData::CrossReference { kind: 6, content: 1, target: "갈피1".into(), shown: "갈피1".into(), link: false, open: 0 }, "참조 갈피1 끝", 0),
            (5, "머지 ", ModifyData::MailMerge { name: "성명".into() }, "머지 {{성명}} 끝", 0),
        ];
        for (paragraph, lead, data, text, gone) in cases {
            let mut document = odd();
            let before = stored(&document);
            let (_, control) = target(&document, paragraph, lead.len());
            let checkpoint = document.checkpoint().unwrap();
            assert!(document.set_modify_data(body(paragraph), control, &data).unwrap(), "{data:?}");
            assert_eq!(document.paragraph_text(body(paragraph)).unwrap(), text, "{data:?}");
            let after = stored(&document);
            assert_eq!(after.len(), before.len(), "{data:?}");
            for (index, (old, new)) in before.iter().zip(&after).enumerate() {
                assert_eq!(old == new, index != paragraph, "{data:?}: paragraph {index}");
            }
            // The other controls of the paragraph (구역·단 정의 in the first) stay as stored.
            let (old, new) = (control_headers(&before[paragraph]), control_headers(&after[paragraph]));
            assert_eq!(new.len() + gone, old.len(), "{data:?}");
            assert_eq!(old.iter().filter(|header| !new.contains(header)).count(), 1, "{data:?}: one control's header changed");
            // Saving writes those records, and the file opens with the change.
            let saved = open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap();
            assert_eq!(stored(&saved), after, "{data:?}");
            assert_eq!(saved.paragraph_text(body(paragraph)).unwrap(), text, "{data:?}");
            if gone == 0 {
                match (&data, saved.modify_data(body(paragraph), control)) {
                    // HWP keeps a field's command alone, not the 날짜 형식 named beside it.
                    (ModifyData::Field { field: FieldInput::Date { command, shown, .. }, .. },
                        Some(ModifyData::Field { field: FieldInput::Date { command: got, shown: seen, .. }, .. })) => {
                        assert_eq!((&got, &seen), (command, shown));
                    }
                    (_, read) => assert_eq!(read.as_ref(), Some(&data)),
                }
            } else {
                assert_eq!(saved.modify_target(TextPosition { paragraph: body(paragraph), byte: lead.len() }), None, "no code left");
            }
            // One undo step: the stored records and the file are as Hangul wrote them again.
            document.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(stored(&document), before, "{data:?}");
            assert!(document.encode(DocumentFormat::Hwp).unwrap() == original, "{data:?}: undone byte for byte");
        }
    }

    /// Stored records the engine would not write the same way stay untouched while another
    /// paragraph changes; a change to the paragraph that holds them is refused.
    #[test]
    fn stored_records_the_engine_cannot_write_are_kept_or_the_change_refused() {
        use ::rhwp::model::control::Control;
        use ::rhwp::parser::{record::Record, tags};
        use ::rhwp::serializer::record_writer::write_records;
        let document = open_document(FIELDS_HWP).unwrap();
        let section = &document.inner.core.document().sections[0];
        // The first paragraph's line record gets a flag the engine's model does not hold.
        let mut records = Record::read_all(section.raw_stream.as_deref().unwrap()).unwrap();
        let line = records.iter().position(|record| record.tag_id == tags::HWPTAG_PARA_LINE_SEG).unwrap();
        assert_eq!(records[line].level, 1);
        *records[line].data.last_mut().unwrap() ^= 0x40;
        let odd = write_records(&records);
        let changed = |paragraph: usize| {
            let mut after = section.paragraphs.clone();
            let field = after[paragraph].controls.iter_mut().find_map(|control| match control {
                Control::Field(field) => Some(field),
                _ => None,
            }).unwrap();
            field.command.push('x');
            after
        };
        let raw = super::records::rewrite_changed(&odd, &section.paragraphs, &changed(1), None).expect("another paragraph");
        let read = |raw: &[u8]| Record::read_all(raw).unwrap().into_iter().map(|record| (record.tag_id, record.level, record.data)).collect::<Vec<_>>();
        let (old, new) = (read(&odd), read(&raw));
        assert_eq!(old.len(), new.len());
        let differing: Vec<usize> = (0..old.len()).filter(|&index| old[index] != new[index]).collect();
        assert_eq!(differing.len(), 1, "one CTRL_HEADER: {differing:?}");
        assert_eq!(new[differing[0]].0, tags::HWPTAG_CTRL_HEADER);
        assert!(differing[0] > line, "the odd line record stays");
        // A command alone leaves the first paragraph's own records, the odd one too, as stored.
        let raw = super::records::rewrite_changed(&odd, &section.paragraphs, &changed(0), None).expect("the field's header alone");
        assert_eq!(read(&raw)[line], old[line]);
        // Its own records would have to be written again for another 문단 모양: refused.
        let mut shaped = section.paragraphs.clone();
        shaped[0].para_shape_id += 1;
        assert_eq!(super::records::rewrite_changed(&odd, &section.paragraphs, &shaped, None), None, "its own paragraph");
        // Nothing changed: the stored records come back as they are.
        assert_eq!(super::records::rewrite_changed(&odd, &section.paragraphs, &section.paragraphs, None), Some(odd));
    }

    /// Hangul 2024's own 고치기 of a link (12-16, `ModifyHyperlink` in a private COM instance):
    /// `hangul-modify-link.hwp` is 앞 [링크글 → https://example.com/a] 끝 with a 문서 요약 field, a
    /// 책갈피 and a 상호 참조 below, and `…-after.hwp` what Hangul saved after the link became
    /// "새 글자 긴 것" → https://example.org/b. Jueony's 고치기 on the first file writes the link's
    /// paragraph as Hangul did and leaves every other paragraph's records as they were.
    #[test]
    fn modify_writes_a_link_s_paragraph_as_hangul_s_own_modify_does() {
        use ::rhwp::parser::tags::{HWPTAG_CTRL_HEADER, HWPTAG_PARA_CHAR_SHAPE, HWPTAG_PARA_TEXT};
        const BEFORE: &[u8] = include_bytes!("../../tests/fixtures/hangul-modify-link.hwp");
        const AFTER: &[u8] = include_bytes!("../../tests/fixtures/hangul-modify-link-after.hwp");
        let mut document = open_document(BEFORE).unwrap();
        let hangul = open_document(AFTER).unwrap();
        let (kind, link) = target(&document, 0, "앞 ".len());
        assert_eq!(kind, ModifyKind::Hyperlink);
        let data = ModifyData::Hyperlink { text: "새 글자 긴 것".into(), uri: "https://example.org/b".into() };
        assert_eq!(hangul.modify_data(body(0), link).as_ref(), Some(&data));
        assert!(document.set_modify_data(body(0), link, &data).unwrap());
        let saved = open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        let (before, mine, theirs) = (stored(&open_document(BEFORE).unwrap()), stored(&saved), stored(&hangul));
        let of = |paragraph: &[(u16, u16, Vec<u8>)], wanted: u16| {
            paragraph.iter().filter(|(tag, level, _)| *tag == wanted && *level == 1).map(|(_, _, data)| data.clone()).collect::<Vec<_>>()
        };
        for tag in [HWPTAG_PARA_TEXT, HWPTAG_PARA_CHAR_SHAPE, HWPTAG_CTRL_HEADER] {
            assert_eq!(of(&mine[0], tag), of(&theirs[0], tag), "tag {tag}");
        }
        assert_eq!(mine.len(), before.len());
        assert!(mine[1..] == before[1..], "the other paragraphs stay as Hangul wrote them");
    }

    /// The same changes in an HWP Jueony wrote: a 문서 요약 field and a 날짜/시간 코드 (each its
    /// own document; the engine puts one field in a paragraph).
    #[test]
    fn modify_changes_fields_of_an_hwp_jueony_saved() {
        let saved = |field: &FieldInput, editable: bool| {
            let mut made = crate::new_document(crate::NewDocument::default()).unwrap();
            made.apply(crate::DocumentEdit::ReplaceText { range: crate::TextRange { paragraph: body(0), bytes: 0..0 }, replacement: "가 " }).unwrap();
            made.insert_field_input(TextPosition { paragraph: body(0), byte: "가 ".len() }, field, editable).unwrap();
            open_document(&made.encode(DocumentFormat::Hwp).unwrap()).unwrap()
        };
        let summary = FieldInput::Summary { command: "$title".into(), shown: "제목".into() };
        let mut document = saved(&summary, true);
        let (kind, control) = target(&document, 0, "가 ".len());
        assert_eq!(kind, ModifyKind::FieldInput);
        assert_eq!(document.modify_data(body(0), control), Some(ModifyData::Field { field: summary, editable: true }));
        let changed = ModifyData::Field { field: FieldInput::Summary { command: "$author".into(), shown: String::new() }, editable: true };
        assert!(document.set_modify_data(body(0), control, &changed).unwrap());
        assert_eq!(document.paragraph_text(body(0)).unwrap(), "가 ");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert!(matches!(reopened.modify_data(body(0), control),
                Some(ModifyData::Field { field: FieldInput::Summary { command, .. }, .. }) if command == "$author"), "{format:?}");
        }
        // Hangul 2024 (12-15): the changed field shows the new item's value (지은이 to 주제 showed
        // the document's 주제), in place of the old text.
        let subject = ModifyData::Field { field: FieldInput::Summary { command: "$subject".into(), shown: "주제값".into() }, editable: true };
        assert!(document.set_modify_data(body(0), control, &subject).unwrap());
        assert_eq!(document.paragraph_text(body(0)).unwrap(), "가 주제값");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.paragraph_text(body(0)).unwrap(), "가 주제값", "{format:?}");
            assert_eq!(reopened.modify_data(body(0), control), Some(subject.clone()), "{format:?}");
        }
        let date =FieldInput::Date { command: r"\:1년 2월 3일;0;".into(), format: "YYYY년 M월 D일".into(), shown: "2026년 12월 14일".into() };
        let mut document = saved(&date, false);
        let (_, control) = target(&document, 0, "가 ".len());
        assert!(document.set_modify_data(body(0), control, &ModifyData::DateText { text: "2026. 12. 14.".into() }).unwrap());
        assert_eq!(document.paragraph_text(body(0)).unwrap(), "가 2026. 12. 14.");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.paragraph_text(body(0)).unwrap(), "가 2026. 12. 14.", "{format:?}");
            assert_eq!(reopened.modify_target(TextPosition { paragraph: body(0), byte: "가 ".len() }), None, "{format:?}");
        }
    }

    #[test]
    fn modify_keeps_each_field_s_kind_and_refuses_what_hangul_cannot_store() {
        let mut document = open_document(FIELDS_HWPX).unwrap();
        let (_, summary) = target(&document, 1, "요약 ".len());
        let (_, reference) = target(&document, 4, "참조 ".len());
        let (_, merge) = target(&document, 5, "머지 ".len());
        let before = document.encode(DocumentFormat::Hwpx).unwrap();
        for (paragraph, control, data) in [
            // 고치기 shows the field's own tab alone.
            (1, summary, ModifyData::Field { field: FieldInput::UserInfo { command: "$UserName".into(), shown: String::new() }, editable: true }),
            (1, summary, ModifyData::Field { field: FieldInput::Summary { command: "title".into(), shown: String::new() }, editable: true }),
            (1, summary, ModifyData::DateText { text: "글".into() }),
            (4, reference, ModifyData::CrossReference { kind: 5, content: 0, target: "갈피1".into(), shown: "1".into(), link: false, open: 0 }),
            (4, reference, ModifyData::CrossReference { kind: 6, content: 2, target: "갈피1".into(), shown: "1".into(), link: false, open: 0 }),
            (4, reference, ModifyData::CrossReference { kind: 6, content: 0, target: "갈;피".into(), shown: "1".into(), link: false, open: 0 }),
            (5, merge, ModifyData::MailMerge { name: "{이름}".into() }),
        ] {
            assert!(document.set_modify_data(body(paragraph), control, &data).is_err(), "{data:?}");
        }
        assert_eq!(document.encode(DocumentFormat::Hwpx).unwrap(), before);
    }

    /// Hangul 2024 (12-15, a private COM instance): 고치기 on a 책갈피 or a 블록 책갈피 opens 책갈피
    /// 이름 바꾸기. The name is kept as typed, spaces too; an empty one or another bookmark's is
    /// refused; Hangul saved ` 새 갈피 ` in `hp:bookmark` and the block's in `fieldBegin name`.
    #[test]
    fn modify_renames_a_bookmark_or_a_block_bookmark_in_both_formats() {
        const RENAME_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-bookmark-rename.hwp");
        const RENAME_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-bookmark-rename.hwpx");
        let section_xml = |bytes: &[u8]| ::rhwp::parser::hwpx::reader::HwpxReader::open(bytes).unwrap().read_file("Contents/section0.xml").unwrap();
        let named = |name: &str, others: &[&str]| ModifyData::Bookmark { name: name.into(), others: others.iter().map(|other| (*other).to_owned()).collect() };
        // Hangul's HWP after its own rename of the 책갈피: the name alone in the CTRL_DATA.
        let hangul = open_document(include_bytes!("../../tests/fixtures/hangul-bookmark-renamed.hwp")).unwrap();
        let (_, point) = target(&hangul, 0, "앞 ".len());
        assert_eq!(hangul.modify_data(body(0), point), Some(named(" 새 갈피 ", &["블록갈피"])));
        // Hangul's file: 앞 [책갈피 갈피1]블[블록 책갈피 블록갈피: 록글 ]뒤 | 둘째 줄.
        for (label, bytes) in [("hwp", RENAME_HWP), ("hwpx", RENAME_HWPX)] {
            let mut document = open_document(bytes).unwrap();
            let (kind, point) = target(&document, 0, "앞 ".len());
            assert_eq!(kind, ModifyKind::Bookmark, "{label}");
            let (kind, block) = target(&document, 0, "앞 블록".len());
            assert_eq!(kind, ModifyKind::Bookmark, "{label}: inside the block");
            assert_ne!(point, block, "{label}");
            assert_eq!(document.modify_data(body(0), point), Some(named("갈피1", &["블록갈피"])), "{label}");
            assert_eq!(document.modify_data(body(0), block), Some(named("블록갈피", &["갈피1"])), "{label}");
            let before = document.encode(DocumentFormat::Hwpx).unwrap();
            for refused in ["", "  ", "블록갈피", "줄\n바꿈"] {
                assert!(document.set_modify_data(body(0), point, &named(refused, &[])).is_err(), "{label} {refused:?}");
            }
            assert!(!document.set_modify_data(body(0), point, &named("갈피1", &[])).unwrap(), "{label}: its own name");
            assert_eq!(document.encode(DocumentFormat::Hwpx).unwrap(), before, "{label}: nothing changed");
            // One edit each; the caller's list of other names does not count.
            let checkpoint = document.checkpoint().unwrap();
            assert!(document.set_modify_data(body(0), point, &named(" 새 갈피 ", &[])).unwrap(), "{label}");
            assert!(document.set_modify_data(body(0), block, &named("새블록", &["아무"])).unwrap(), "{label}");
            assert!(document.set_modify_data(body(0), block, &named(" 새 갈피 ", &[])).is_err(), "{label}: taken now");
            assert_eq!(document.paragraph_text(body(0)).unwrap(), "앞 블록글 뒤", "{label}");
            for format in saved_formats(label) {
                let saved = document.encode(format).unwrap();
                let reopened = open_document(&saved).unwrap();
                assert_eq!(reopened.modify_data(body(0), point), Some(named(" 새 갈피 ", &["새블록"])), "{label} → {format:?}");
                assert_eq!(reopened.modify_data(body(0), block), Some(named("새블록", &[" 새 갈피 "])), "{label} → {format:?}");
                assert_eq!(reopened.paragraph_text(body(0)).unwrap(), "앞 블록글 뒤", "{label} → {format:?}");
                if format == DocumentFormat::Hwpx {
                    let xml = section_xml(&saved);
                    assert!(xml.contains(r#"<hp:bookmark name=" 새 갈피 "/>"#), "{label}: as Hangul saved it");
                    assert!(xml.contains(r#"type="BOOKMARK" name="새블록""#), "{label}: the block's name");
                    assert!(!xml.contains("블록갈피") && !xml.contains("갈피1"), "{label}: the old names are gone");
                }
            }
            document.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(document.modify_data(body(0), point), Some(named("갈피1", &["블록갈피"])), "{label}: undone");
        }
    }

    /// What Hangul 2024 saved (12-16, a private COM instance, `IndexMark` and `Comment`):
    /// 색인 [색인 표시 첫낱말/둘낱말] 뒤 | 설명 [숨은 설명 숨은 글/둘째 줄] 뒤 | 지울색인 [색인 표시
    /// 지울낱말] 끝 | 지울설명 [숨은 설명 지울 글] 끝.
    const MARKS_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-comment-index.hwp");
    const MARKS_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-comment-index.hwpx");

    fn mark(first: &str, second: &str) -> ModifyData {
        ModifyData::IndexMark { first: first.into(), second: second.into() }
    }

    fn comment(text: &str) -> ModifyData {
        ModifyData::HiddenComment { text: text.into(), objects: 0 }
    }

    /// The control 고치기 finds from the end of body paragraph `paragraph` (its one 색인 표시 or
    /// 숨은 설명, `lead` the text before it), in that paragraph.
    fn after(document: &crate::Document, paragraph: usize, lead: &str) -> usize {
        let end = document.paragraph_text(body(paragraph)).unwrap().len();
        assert!(document.paragraph_text(body(paragraph)).unwrap().starts_with(lead));
        let found = document.modify_target(TextPosition { paragraph: body(paragraph), byte: end }).expect("a control");
        assert_eq!(found.at.paragraph, body(paragraph), "the control of paragraph {paragraph}");
        found.control
    }

    /// The engine writes the 색인 표시 and 숨은 설명 of Hangul's HWP as Hangul stored them: the
    /// 색인 표시's last four bytes and the 숨은 설명's list header are kept as read.
    #[test]
    fn hangul_s_index_marks_and_hidden_comments_write_back_as_stored() {
        use ::rhwp::parser::record::Record;
        for bytes in [MARKS_HWP, HWP] {
            let document = open_document(bytes).unwrap();
            let section = &document.inner.core.document().sections[0];
            let stored = Record::read_all(section.raw_stream.as_deref().unwrap()).unwrap();
            let mut written = Vec::new();
            ::rhwp::serializer::body_text::serialize_paragraph_list(&section.paragraphs, 0, &mut written);
            let controls = |records: &[Record]| -> Vec<(u16, u16, Vec<u8>)> {
                // A 색인 표시 header, and each 숨은 설명 header with the list header after it.
                let mut found = Vec::new();
                for (index, record) in records.iter().enumerate() {
                    let id = record.data.get(..4).map(|id| u32::from_le_bytes(id.try_into().unwrap()));
                    if record.tag_id == ::rhwp::parser::tags::HWPTAG_CTRL_HEADER
                        && matches!(id, Some(::rhwp::parser::tags::CTRL_INDEX_MARK | ::rhwp::parser::tags::CTRL_HIDDEN_COMMENT))
                    {
                        found.push((record.tag_id, record.level, record.data.clone()));
                        if id == Some(::rhwp::parser::tags::CTRL_HIDDEN_COMMENT) {
                            let list = &records[index + 1];
                            found.push((list.tag_id, list.level, list.data.clone()));
                        }
                    }
                }
                found
            };
            let (stored, written) = (controls(&stored), controls(&written));
            assert!(!stored.is_empty());
            assert_eq!(written, stored);
        }
    }

    /// 고치기 of Hangul's own 색인 표시 and 숨은 설명: in HWP only that paragraph's records change,
    /// and both formats keep the new values after saving.
    #[test]
    fn modify_changes_hangul_s_index_marks_and_hidden_comments_in_both_formats() {
        for (label, bytes) in [("hwp", MARKS_HWP), ("hwpx", MARKS_HWPX)] {
            let mut document = open_document(bytes).unwrap();
            let index = after(&document, 0, "색인 ");
            let hidden = after(&document, 1, "설명 ");
            assert_eq!(document.modify_data(body(0), index), Some(mark("첫낱말", "둘낱말")), "{label}");
            assert_eq!(document.modify_data(body(1), hidden), Some(comment("숨은 글\n둘째 줄")), "{label}");
            let before = (label == "hwp").then(|| stored(&document));
            let checkpoint = document.checkpoint().unwrap();
            assert!(document.set_modify_data(body(0), index, &mark("고친낱말", "")).unwrap(), "{label}");
            assert!(document.set_modify_data(body(1), hidden, &comment("고친 글\n둘째 줄\n셋째 줄")).unwrap(), "{label}");
            if let Some(before) = &before {
                let now = stored(&open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap());
                assert_eq!(now.len(), before.len(), "{label}");
                for (paragraph, (old, new)) in before.iter().zip(&now).enumerate() {
                    assert_eq!(old == new, paragraph > 1, "{label}: paragraph {paragraph}");
                }
            }
            for format in saved_formats(label) {
                let reopened = open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(reopened.modify_data(body(0), index), Some(mark("고친낱말", "")), "{label} → {format:?}");
                assert_eq!(reopened.modify_data(body(1), hidden), Some(comment("고친 글\n둘째 줄\n셋째 줄")), "{label} → {format:?}");
                assert_eq!(reopened.modify_data(body(2), after(&reopened, 2, "지울색인 ")), Some(mark("지울낱말", "")), "{label} → {format:?}");
                assert_eq!(reopened.paragraph_text(body(1)).unwrap(), "설명  뒤", "{label} → {format:?}");
            }
            // One undo step each brings Hangul's file back byte for byte.
            document.restore_checkpoint(&checkpoint).unwrap();
            if label == "hwp" {
                assert!(document.encode(DocumentFormat::Hwp).unwrap() == open_document(MARKS_HWP).unwrap().encode(DocumentFormat::Hwp).unwrap(), "undone");
            }
        }
    }

    /// Taking Hangul's own 색인 표시 and 숨은 설명 away: the text stays, the other paragraphs'
    /// records stay as stored, and the saved file has neither.
    #[test]
    fn delete_takes_hangul_s_index_mark_and_hidden_comment_away_in_both_formats() {
        for (label, bytes) in [("hwp", MARKS_HWP), ("hwpx", MARKS_HWPX)] {
            let mut document = open_document(bytes).unwrap();
            let before = (label == "hwp").then(|| stored(&document));
            let index = after(&document, 2, "지울색인 ");
            let hidden = after(&document, 3, "지울설명 ");
            assert_eq!(document.modify_data(body(3), hidden), Some(comment("지울 글")), "{label}");
            // Not one of the two kinds: refused.
            assert_eq!(document.delete_marked_control(body(2), index + 1), Err(crate::EditDocumentError::InvalidRange), "{label}");
            document.delete_marked_control(body(2), index).unwrap();
            document.delete_marked_control(body(3), hidden).unwrap();
            if let Some(before) = &before {
                let now = stored(&open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap());
                for (paragraph, (old, new)) in before.iter().zip(&now).enumerate() {
                    assert_eq!(old == new, paragraph < 2, "{label}: paragraph {paragraph}");
                }
            }
            for format in saved_formats(label) {
                let reopened = open_document(&document.encode(format).unwrap()).unwrap();
                for (paragraph, text) in [(2, "지울색인  끝"), (3, "지울설명  끝")] {
                    assert_eq!(reopened.paragraph_text(body(paragraph)).unwrap(), text, "{label} → {format:?}");
                    assert!(!reopened.inner.core.document().sections[0].paragraphs[paragraph].controls.iter()
                        .any(|control| matches!(control, ::rhwp::model::control::Control::IndexMark(_) | ::rhwp::model::control::Control::HiddenComment(_))),
                        "{label} → {format:?}: paragraph {paragraph}");
                }
                assert_eq!(reopened.modify_data(body(0), after(&reopened, 0, "색인 ")), Some(mark("첫낱말", "둘낱말")), "{label} → {format:?}");
                assert_eq!(reopened.modify_data(body(1), after(&reopened, 1, "설명 ")), Some(comment("숨은 글\n둘째 줄")), "{label} → {format:?}");
            }
        }
    }
}
