//! 필드 입력 (Hangul 2024's Ctrl+K,E): a 누름틀 with its 안내문, 메모 and 이름, or a 사용자 정보,
//! 문서 요약, 작성한 날짜 or 파일 이름/경로 field, written with the type, command and parameters
//! Hangul 2024 writes for each. The engine inserts only 누름틀, so the other fields start as an
//! empty 누름틀 that takes the shown text and then becomes the field.
use std::collections::HashMap;

use ::rhwp::model::control::{Control, Field, FieldType, Parameter, ParameterList};
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::model::shape::ShapeObject;

use super::EngineDocument;
use super::preservation::{copy_section_model, raw_section_can_rebuild};
use crate::{BodyParagraph, DocumentFormat, EditDocumentError, TextPosition};

/// What 필드 입력 puts in. `shown` is the text the field shows until Hangul refreshes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldInput {
    /// 누름틀: 입력할 내용의 안내문, 메모 내용 and 필드 이름.
    ClickHere { guide: String, memo: String, name: String },
    /// 사용자 정보, such as `$UserName` or `$Company`.
    UserInfo { command: String, shown: String },
    /// 문서 요약, such as `$title` or `$author`.
    Summary { command: String, shown: String },
    /// 작성한 날짜: Hangul's date command and the format it names, such as `YYYY년 M월 D일`.
    DocDate { command: String, format: String, shown: String },
    /// 날짜/시간 코드 (Ctrl+K,C): today in the format chosen in 날짜/시간 형식, such as `:1년 2월 3일`
    /// (`YYYY년 M월 D일`); Hangul shows the current date in it whenever the file is opened.
    Date { command: String, format: String, shown: String },
    /// 파일 이름/경로: `$F` for the file name, `$P$F` for the file with its path (경로 포함).
    Path { command: String, shown: String },
}

/// HWP's control id for a four-letter field tag such as `%usr`.
const fn ctrl_id(tag: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*tag)
}

/// The field type, HWP control id and HWPX parameters Hangul 2024 writes for `input`
/// (read from fields it saved). None for a 누름틀, which the engine writes itself.
pub(crate) fn hangul_field(input: &FieldInput) -> Option<(FieldType, u32, String, ParameterList)> {
    let text = |key: &str, value: &str| Parameter::String { name: Some(key.to_owned()), value: value.to_owned(), preserve_space: false };
    let list = |command: &str, extra: Vec<Parameter>| {
        let mut items = vec![Parameter::Integer { name: Some("Prop".to_owned()), value: 8 }, text("Command", command)];
        items.extend(extra);
        ParameterList { name: Some(String::new()), items }
    };
    Some(match input {
        FieldInput::ClickHere { .. } => return None,
        FieldInput::UserInfo { command, .. } => {
            (FieldType::UserInfo, ctrl_id(b"%usr"), command.clone(), list(command, vec![text("Category", command)]))
        }
        FieldInput::Summary { command, .. } => {
            (FieldType::Summary, ctrl_id(b"%smr"), command.clone(), list(command, vec![text("Property", command)]))
        }
        FieldInput::DocDate { command, format, .. } => (
            FieldType::DocDate, ctrl_id(b"%ddt"), command.clone(),
            list(command, vec![text("DateNation", "KOR"), text("DateFormat", format)]),
        ),
        FieldInput::Date { command, format, .. } => (
            FieldType::Date, ctrl_id(b"%dte"), command.clone(),
            list(command, vec![text("DateNation", "KOR"), text("DateFormat", format)]),
        ),
        FieldInput::Path { command, .. } => {
            (FieldType::Path, ctrl_id(b"%pat"), command.clone(), list(command, vec![text("Format", command)]))
        }
    })
}

fn plain(text: &str, limit: usize) -> bool {
    text.chars().count() <= limit && !text.chars().any(char::is_control)
}

/// Whether every text of `input` can go into a field: one line, of a sensible length.
pub(crate) fn valid_field_input(input: &FieldInput) -> bool {
    match input {
        FieldInput::ClickHere { guide, memo, name } => plain(guide, 256) && plain(memo, 1024) && plain(name, 64),
        FieldInput::UserInfo { command, shown } | FieldInput::Summary { command, shown } | FieldInput::Path { command, shown } => {
            command.starts_with('$') && plain(command, 64) && plain(shown, 1024)
        }
        FieldInput::DocDate { command, format, shown } | FieldInput::Date { command, format, shown } => {
            !command.is_empty() && plain(command, 64) && plain(format, 64) && plain(shown, 256)
        }
    }
}

impl EngineDocument {
    /// The type, command and shown text of every field in body paragraph `at`, in order.
    fn paragraph_fields(&self, at: BodyParagraph) -> Vec<(FieldType, String, String)> {
        let Some(paragraph) = self.core.document().sections.get(at.section).and_then(|section| section.paragraphs.get(at.paragraph)) else {
            return Vec::new();
        };
        paragraph.field_ranges.iter().filter_map(|range| {
            let Some(Control::Field(field)) = paragraph.controls.get(range.control_idx) else { return None };
            let shown: String = paragraph.text.chars().skip(range.start_char_idx)
                .take(range.end_char_idx.saturating_sub(range.start_char_idx)).collect();
            Some((field.field_type, field.command.clone(), shown))
        }).collect()
    }

    /// 필드 입력's 넣기: puts `input` at `at`; `editable` is 양식 모드에서 편집 가능. Returns the
    /// caret after the field. It must survive HWP and HWPX saves, or nothing changes.
    pub(crate) fn insert_field_input(&mut self, at: TextPosition, input: &FieldInput, editable: bool) -> Result<TextPosition, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        if !valid_field_input(input) {
            return Err(InvalidRange);
        }
        let BodyParagraph { section, paragraph } = at.paragraph;
        let text = &self.core.document().sections.get(section).ok_or(InvalidRange)?.paragraphs.get(paragraph).ok_or(InvalidRange)?.text;
        let char_offset = text.get(..at.byte).ok_or(InvalidRange)?.chars().count();
        let before = self.paragraph_fields(at.paragraph).len();
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| -> Result<TextPosition, EditDocumentError> {
            let (guide, memo, name) = match input {
                FieldInput::ClickHere { guide, memo, name } => (guide.as_str(), memo.as_str(), name.as_str()),
                _ => ("", "", ""),
            };
            let reply = self.atomic_edit(|core| {
                core.insert_click_here_field_at(section, paragraph, char_offset, guide, memo, name, editable).map_err(|_| UnsupportedContent)
            })?;
            let Some((field_type, ctrl, command, parameters)) = hangul_field(input) else {
                // A 누름틀 is the engine's own; the caret stays where it was, before the field.
                let check = |candidate: &EngineDocument| {
                    let fields = candidate.paragraph_fields(at.paragraph);
                    fields.len() == before + 1 && fields.iter().any(|(kind, _, _)| *kind == FieldType::ClickHere)
                };
                return check(self).then_some(at).ok_or(EditFailed);
            };
            let shown = match input {
                FieldInput::UserInfo { shown, .. } | FieldInput::Summary { shown, .. }
                | FieldInput::DocDate { shown, .. } | FieldInput::Date { shown, .. }
                | FieldInput::Path { shown, .. } => shown.clone(),
                FieldInput::ClickHere { .. } => String::new(),
            };
            let reply: serde_json::Value = serde_json::from_str(&reply).map_err(|_| EditFailed)?;
            let field_id = reply["fieldId"].as_u64().and_then(|id| u32::try_from(id).ok()).ok_or(EditFailed)?;
            let address = self.body_fields().map_err(|_| UnsupportedContent)?.into_iter()
                .find(|field| field.address.field_id == field_id).ok_or(EditFailed)?.address;
            if !shown.is_empty() {
                self.replace_body_field_value(address, &shown).map_err(|_| UnsupportedContent)?;
            }
            let mut staged = self.core.document().clone();
            let body = staged.sections.get_mut(section).ok_or(EditFailed)?;
            let Some(Control::Field(field)) = body.paragraphs.get_mut(paragraph).and_then(|p| p.controls.get_mut(address.control)) else {
                return Err(EditFailed);
            };
            convert_field(field, field_type, ctrl, &command, parameters, editable);
            body.raw_stream = None;
            self.core.set_document(staged);
            let check = |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
                let fields = candidate.paragraph_fields(at.paragraph);
                (fields.len() == before + 1
                    && fields.iter().any(|(kind, found, text)| *kind == field_type && *found == command && *text == shown))
                    .then_some(()).ok_or(EditFailed)
            };
            check(self)?;
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                check(&EngineDocument::open(&self.encode(format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?)?;
            }
            // The caret goes after the shown text, as after typing it.
            Ok(TextPosition { paragraph: at.paragraph, byte: at.byte + shown.len() })
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result
    }
}

/// A moment of local time, as 날짜/시간 코드 shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalMoment {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    /// 0 is Sunday.
    pub weekday: u16,
    pub hour: u16,
    pub minute: u16,
}

/// The text Hangul 2024 shows for a 날짜/시간 코드 whose command is `command`, at `now`, or None
/// for a command it cannot read. Commands are read from files Hangul saved:
/// `[D|d|T|t]\:[pattern];0;` (or the short `:pattern` before a 날짜/시간 형식 is chosen). A
/// letter names a whole format (D 2026년 12월 13일 일요일, d 2026-12-13, T 5:53, t 오전 5:53); in a
/// pattern 1 is the year, ! the year's last two digits, 2 the month, 3 the day, 4 the hour on a
/// 12-hour clock, 5 the minute, 6 the weekday, 7 오전/오후, + A.M./P.M., ~6 and ~9 the Japanese and
/// Chinese weekday; a 0 before a digit pads it to two digits and `\` takes the next character
/// as it is. The `;0;` names 한국, the only country whose formats are known.
pub fn date_code_text(command: &str, now: LocalMoment) -> Option<String> {
    let LocalMoment { year, month, day, weekday, hour, minute } = now;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || weekday > 6 || hour > 23 || minute > 59 {
        return None;
    }
    let colon = command.find(':')?;
    let head = &command[..colon];
    let head = head.strip_suffix('\\').unwrap_or(head);
    let mut body = &command[colon + 1..];
    if let Some(open) = body.strip_suffix(';') {
        let split = open.rfind(';')?;
        if &open[split + 1..] != "0" {
            return None;
        }
        body = &open[..split];
    }
    let weekday = usize::from(weekday);
    let korean = ["일", "월", "화", "수", "목", "금", "토"][weekday];
    let twelve = if hour % 12 == 0 { 12 } else { hour % 12 };
    let morning = hour < 12;
    let half = if morning { "오전" } else { "오후" };
    match (head, body.is_empty()) {
        ("D", true) => return Some(format!("{year}년 {month}월 {day}일 {korean}요일")),
        ("d", true) => return Some(format!("{year:04}-{month:02}-{day:02}")),
        ("T", true) => return Some(format!("{hour}:{minute:02}")),
        ("t", true) => return Some(format!("{half} {twelve}:{minute:02}")),
        ("", false) => {}
        _ => return None,
    }
    let number = |code: char| -> Option<u16> {
        Some(match code {
            '2' => month,
            '3' => day,
            '4' => twelve,
            '5' => minute,
            _ => return None,
        })
    };
    let mut shown = String::new();
    let mut chars = body.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => shown.push(chars.next()?),
            '0' => shown.push_str(&format!("{:02}", number(chars.next()?)?)),
            '1' => shown.push_str(&year.to_string()),
            '!' => shown.push_str(&format!("{:02}", year % 100)),
            '2'..='5' => shown.push_str(&number(ch)?.to_string()),
            '6' => shown.push_str(korean),
            '7' => shown.push_str(half),
            '+' => shown.push_str(if morning { "A.M." } else { "P.M." }),
            '~' => shown.push_str(match chars.next()? {
                '6' => ["日", "月", "火", "水", "木", "金", "土"][weekday],
                '9' => ["日", "一", "二", "三", "四", "五", "六"][weekday],
                _ => return None,
            }),
            '8' | '9' => return None,
            _ => shown.push(ch),
        }
    }
    Some(shown)
}

impl EngineDocument {
    /// What Hangul does to 날짜/시간 코드 when it opens a file: each DATE field shows `now` in its
    /// command's format (작성한 날짜 and the other fields keep their text), wherever it stands:
    /// body, table cells, text boxes, 머리말, 꼬리말, 각주, 미주 and 바탕쪽 (Hangul 2024 refreshed a
    /// code in each of the first six when it opened a file). The field keeps its properties.
    /// Returns how many fields changed; a field that cannot be rewritten keeps its stored text.
    pub(crate) fn refresh_date_codes(&mut self, now: LocalMoment) -> usize {
        self.refresh_fields(FieldType::Date, &|command| date_code_text(command, now), 256)
    }

    /// What Hangul 2024 does to 문서 요약 fields when the summary changes (12-15: 제목 changed to
    /// "새제목" and the 제목 field already in the document showed "새제목" at once): each field shows
    /// its item of `values` (제목, 주제, 지은이, 키워드, 설명 = 한글's 기타, 날짜) on one line,
    /// wherever it stands (12-17: 날짜 changed to "날짜값 1" showed in the `$date` field at once).
    /// Returns how many fields changed.
    pub(crate) fn refresh_summary_fields(&mut self, values: &[String; 6]) -> usize {
        self.refresh_fields(FieldType::Summary, &|command| summary_field_text(command, values), 1024)
    }

    /// 사용자 정보 fields showing 환경 설정's 사용자 정보 anew: each field whose command `shown`
    /// knows (`$UserName`, `$Company`, ...) shows that text on one line, wherever it stands. Hangul
    /// 2024's help says the field shows what 환경 설정 holds; its behaviour after a change was not
    /// measured (Hangul keeps 사용자 정보 in the user's registry). Returns how many fields changed.
    pub(crate) fn refresh_user_info_fields(&mut self, shown: &dyn Fn(&str) -> Option<String>) -> usize {
        let one_line = |command: &str| shown(command).map(|text| text.trim().chars().map(|unit| if unit.is_control() { ' ' } else { unit }).take(1024).collect());
        // The stored items of 문서 속성 삽입 are 문서 요약 fields the six summary strings do not cover.
        let stored = |command: &str| if STORED_ITEMS.contains(&command) { one_line(command) } else { None };
        self.refresh_fields(FieldType::UserInfo, &one_line, 1024) + self.refresh_fields(FieldType::Summary, &stored, 1024)
    }

    /// Gives every field of `kind` the text `due` has for its command (None leaves it), at most
    /// `limit` characters on one line, wherever it stands. The field keeps its properties.
    fn refresh_fields(&mut self, kind: FieldType, due: &dyn Fn(&str) -> Option<String>, limit: usize) -> usize {
        // The core rewrites and lays out the fields it finds itself: the body and its cells and
        // text boxes. A field whose ID another field shares is left to the walk below.
        let found = self.core.collect_all_fields();
        let mut seen: HashMap<u32, usize> = HashMap::new();
        for info in &found {
            *seen.entry(info.field.field_id).or_default() += 1;
        }
        let reached: HashMap<u32, (u32, Option<String>)> = found.iter()
            .filter(|info| info.field.field_type == kind && info.field.ctrl_id != 0 && seen[&info.field.field_id] == 1)
            .map(|info| {
                let shown = due(&info.field.command).filter(|shown| *shown != info.value && plain(shown, limit));
                (info.field.field_id, (info.field.properties, shown))
            })
            .collect();
        let mut refreshed = HashMap::new();
        for (&id, (properties, shown)) in &reached {
            if let Some(shown) = shown {
                if self.core.set_field_value_by_id(id, shown).is_ok() {
                    refreshed.insert(id, *properties);
                }
            }
        }
        // Everything else is rewritten in the model: 머리말, 꼬리말, notes and 바탕쪽 and what they
        // hold. Filling a field also marks it filled (bit 15); Hangul's refresh changes only the
        // text, so the core's fields get their properties back here.
        let mut staged = self.core.document().clone();
        let mut walk = FieldWalk { kind, due, limit, reached: &reached, refreshed: &refreshed, changed: 0, touched: false };
        let mut changed = refreshed.len();
        let mut touched = false;
        for (section, original) in staged.sections.iter_mut().zip(&self.core.document().sections) {
            walk.changed = 0;
            walk.touched = false;
            for master in &mut section.section_def.master_pages {
                walk.paragraphs(&mut master.paragraphs, false);
            }
            walk.paragraphs(&mut section.paragraphs, true);
            if !walk.touched {
                continue;
            }
            if !raw_section_can_rebuild(original, &copy_section_model(original)) {
                // The stored section cannot be written again from the model; it keeps its text.
                *section = original.clone();
                continue;
            }
            section.raw_stream = None;
            touched = true;
            changed += walk.changed;
        }
        if touched {
            self.core.set_document(staged);
        }
        changed
    }
}

/// 마지막 저장한 사람, 만든 날짜 and 마지막 저장한 날짜, as fields.
const STORED_ITEMS: [&str; 3] = ["$lastsaveby", "$createtime", "$modifiedtime"];

/// 문서 요약's commands and the summary string (제목, 주제, 지은이, 키워드, 설명, 날짜) each shows.
const SUMMARY_VALUES: [(&str, usize); 6] =
    [("$title", 0), ("$subject", 1), ("$author", 2), ("$keyword", 3), ("$etc", 4), ("$date", 5)];

/// The text a 문서 요약 field with `command` shows for the summary `values`: its string on one
/// line (a line break or tab becomes a space) of at most 1024 characters, as 필드 입력 puts it
/// in; None for an unknown command.
pub(crate) fn summary_field_text(command: &str, values: &[String; 6]) -> Option<String> {
    let index = SUMMARY_VALUES.iter().find(|entry| entry.0 == command)?.1;
    Some(values[index].trim().chars().map(|unit| if unit.is_control() { ' ' } else { unit }).take(1024).collect())
}

/// The walk over every paragraph list for [`EngineDocument::refresh_fields`].
struct FieldWalk<'a> {
    kind: FieldType,
    due: &'a dyn Fn(&str) -> Option<String>,
    limit: usize,
    /// The fields the core reached: their stored properties and the text due, if any.
    reached: &'a HashMap<u32, (u32, Option<String>)>,
    /// The fields the core rewrote, with the properties they had.
    refreshed: &'a HashMap<u32, u32>,
    changed: usize,
    touched: bool,
}

impl FieldWalk<'_> {
    /// `core` is whether the core's own field search reaches these paragraphs.
    fn paragraphs(&mut self, paragraphs: &mut [Paragraph], core: bool) {
        for paragraph in paragraphs {
            self.paragraph(paragraph, core);
            for control in &mut paragraph.controls {
                match control {
                    Control::Table(table) => {
                        for cell in &mut table.cells {
                            self.paragraphs(&mut cell.paragraphs, core);
                        }
                        if let Some(caption) = table.caption.as_mut() {
                            self.paragraphs(&mut caption.paragraphs, false);
                        }
                    }
                    Control::Shape(shape) => self.shape(shape, core),
                    Control::Picture(picture) => {
                        if let Some(caption) = picture.caption.as_mut() {
                            self.paragraphs(&mut caption.paragraphs, false);
                        }
                    }
                    Control::Header(header) => self.paragraphs(&mut header.paragraphs, false),
                    Control::Footer(footer) => self.paragraphs(&mut footer.paragraphs, false),
                    Control::Footnote(note) => self.paragraphs(&mut note.paragraphs, false),
                    Control::Endnote(note) => self.paragraphs(&mut note.paragraphs, false),
                    _ => {}
                }
            }
        }
    }

    fn shape(&mut self, shape: &mut ShapeObject, core: bool) {
        match shape {
            ShapeObject::Group(group) => {
                for child in &mut group.children {
                    self.shape(child, core);
                }
                return;
            }
            ShapeObject::Picture(_) | ShapeObject::Chart(_) | ShapeObject::Ole(_) => return,
            _ => {}
        }
        if let Some(drawing) = shape.drawing_mut() {
            if let Some(text_box) = drawing.text_box.as_mut() {
                self.paragraphs(&mut text_box.paragraphs, core);
            }
        }
    }

    fn paragraph(&mut self, paragraph: &mut Paragraph, core: bool) {
        for index in 0..paragraph.field_ranges.len() {
            let range = paragraph.field_ranges[index].clone();
            let Some(Control::Field(field)) = paragraph.controls.get_mut(range.control_idx) else { continue };
            if field.field_type != self.kind {
                continue;
            }
            if core && self.reached.contains_key(&field.field_id) {
                if let Some(&properties) = self.refreshed.get(&field.field_id) {
                    if field.properties != properties {
                        field.properties = properties;
                        self.touched = true;
                    }
                }
                continue;
            }
            let Some(shown) = (self.due)(&field.command) else { continue };
            let start = range.start_char_idx;
            let count = range.end_char_idx.saturating_sub(start);
            let stored: String = paragraph.text.chars().skip(start).take(count).collect();
            // Emptying a field here would leave its markers side by side; it keeps its text.
            if stored == shown || shown.is_empty() || !plain(&shown, self.limit) || stored.chars().count() != count {
                continue;
            }
            // The new text goes in after the old text's first character, between two characters
            // of the field, and the old text is then taken out around it. Emptying the field first
            // would leave its begin and end markers side by side, and the new text would land
            // outside them. An empty field (Hangul fills one when it opens the file) gets its
            // text placed between its markers.
            let length = shown.chars().count();
            if count == 0 {
                if !fill_empty_field(paragraph, start, &shown) {
                    continue;
                }
            } else {
                paragraph.insert_text_at(start + 1, &shown);
                paragraph.delete_text_at(start, 1);
                if count > 1 {
                    paragraph.delete_text_at(start + length, count - 1);
                }
            }
            let Some(range) = paragraph.field_ranges.get_mut(index) else { continue };
            range.start_char_idx = start;
            range.end_char_idx = start + length;
            self.changed += 1;
            self.touched = true;
        }
    }
}

/// Puts `text` into the empty field whose begin and end markers stand side by side at character
/// `start`, between the markers. Only that field may stand there: its begin (8 code units) and
/// end (8) are then the whole gap before the character at `start`, or everything after the last
/// character. The engine's insert puts text after both markers in the middle of a paragraph and
/// before both at its end; the new characters are moved by one marker. Returns false, changing
/// nothing, when the field does not stand alone.
fn fill_empty_field(paragraph: &mut Paragraph, start: usize, text: &str) -> bool {
    const MARKER: u32 = 8;
    let chars: Vec<char> = paragraph.text.chars().collect();
    let positions = paragraph.control_text_positions();
    let alone = positions.iter().filter(|&&position| position == start).count() == 1
        && paragraph.field_ranges.iter().filter(|range| range.start_char_idx == start || range.end_char_idx == start).count() == 1
        && paragraph.orphan_field_ends.iter().all(|end| end.char_idx != start)
        && paragraph.title_marks.iter().all(|mark| mark.char_idx != start)
        && paragraph.char_offsets.len() == chars.len()
        && start <= chars.len();
    if !alone {
        return false;
    }
    let units = |c: char| c.len_utf16() as u32;
    let before = match start.checked_sub(1) {
        None => 0,
        Some(last) => paragraph.char_offsets[last] + units(chars[last]),
    };
    let after = match paragraph.char_offsets.get(start) {
        Some(&next) => next,
        None => paragraph.char_count.saturating_sub(1),
    };
    if after != before + 2 * MARKER {
        return false;
    }
    let length = text.chars().count();
    paragraph.insert_text_at(start, text);
    let first = paragraph.char_offsets[start];
    let wanted = before + MARKER;
    for offset in &mut paragraph.char_offsets[start..start + length] {
        *offset = *offset + wanted - first;
    }
    true
}

/// Turns the staged empty 누름틀 into the field Hangul writes.
fn convert_field(field: &mut Field, field_type: FieldType, ctrl: u32, command: &str, parameters: ParameterList, editable: bool) {
    field.field_type = field_type;
    field.ctrl_id = ctrl;
    field.command = command.to_owned();
    // Bit 0 is 양식 모드에서 편집 가능; Hangul's Prop parameter is 8 for these fields.
    field.properties = u32::from(editable);
    field.extra_properties = 0x8;
    field.ctrl_data_name = None;
    field.parameters = parameters;
    field.raw_parameters_xml = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DocumentFormat, NewDocument, new_document};

    fn document_with(text: &str) -> crate::Document {
        let mut document = new_document(NewDocument::default()).unwrap();
        if !text.is_empty() {
            document.inner.core.insert_text_native(0, 0, 0, text).unwrap();
        }
        document
    }

    fn fields(document: &crate::Document) -> Vec<(FieldType, String, String)> {
        document.inner.paragraph_fields(BodyParagraph { section: 0, paragraph: 0 })
    }

    #[test]
    fn each_tab_writes_hangul_s_type_and_command_and_survives_both_formats() {
        let cases = [
            (FieldInput::UserInfo { command: "$UserName".into(), shown: String::new() }, FieldType::UserInfo, "$UserName", ""),
            (FieldInput::Summary { command: "$title".into(), shown: "보고서".into() }, FieldType::Summary, "$title", "보고서"),
            (
                FieldInput::DocDate { command: "\\:1년 2월 3일;0;".into(), format: "YYYY년 M월 D일".into(), shown: "2026년 12월 12일".into() },
                FieldType::DocDate, "\\:1년 2월 3일;0;", "2026년 12월 12일",
            ),
            (
                FieldInput::Date { command: ":1년 2월 3일".into(), format: "YYYY년 M월 D일".into(), shown: "2026년 12월 13일".into() },
                FieldType::Date, ":1년 2월 3일", "2026년 12월 13일",
            ),
            (FieldInput::Path { command: "$F".into(), shown: "문서.hwpx".into() }, FieldType::Path, "$F", "문서.hwpx"),
            (
                FieldInput::Path { command: "$P$F".into(), shown: r"C:\문서\보고서.hwpx".into() },
                FieldType::Path, "$P$F", r"C:\문서\보고서.hwpx",
            ),
        ];
        for (input, kind, command, shown) in cases {
            let mut document = document_with("앞뒤");
            let at = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: "앞".len() };
            let caret = document.inner.insert_field_input(at, &input, false).unwrap();
            assert_eq!(caret.byte, "앞".len() + shown.len(), "{input:?}");
            assert_eq!(fields(&document), vec![(kind, command.to_owned(), shown.to_owned())], "{input:?}");
            assert_eq!(document.paragraph_text(at.paragraph).unwrap(), format!("앞{shown}뒤"));
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                let reopened = crate::open_document(&document.encode(format).unwrap()).unwrap();
                assert_eq!(fields(&reopened), vec![(kind, command.to_owned(), shown.to_owned())], "{input:?} {format:?}");
            }
            let hwpx = String::from_utf8_lossy(&document.encode(DocumentFormat::Hwpx).unwrap()).into_owned();
            assert!(!hwpx.is_empty());
        }
    }

    #[test]
    fn changing_the_summary_refreshes_its_fields_as_hangul_does() {
        // Hangul 2024 (12-15): after 제목 became "새제목" the 제목 field showed "새제목" at once.
        // 가[$title 옛제목]나 / 다[$date 날짜글]라 / 마[$author (empty)]바.
        let mut document = document_with("가나");
        let paragraph = |index| BodyParagraph { section: 0, paragraph: index };
        let end = document.paragraph_text(paragraph(0)).unwrap().len();
        document.apply(crate::DocumentEdit::SplitParagraph { at: TextPosition { paragraph: paragraph(0), byte: end } }).unwrap();
        document.apply(crate::DocumentEdit::SplitParagraph { at: TextPosition { paragraph: paragraph(1), byte: 0 } }).unwrap();
        for (index, text) in [(1, "다라"), (2, "마바")] {
            let range = crate::TextRange { paragraph: paragraph(index), bytes: 0..0 };
            document.apply(crate::DocumentEdit::ReplaceText { range, replacement: text }).unwrap();
        }
        let summary = |command: &str, shown: &str| FieldInput::Summary { command: command.into(), shown: shown.into() };
        for (index, input) in [summary("$title", "옛제목"), summary("$date", "날짜글"), summary("$author", "")].iter().enumerate() {
            let at = TextPosition { paragraph: paragraph(index), byte: "가".len() };
            document.inner.insert_field_input(at, input, false).unwrap();
        }
        let texts = |document: &crate::Document| -> Vec<String> {
            (0..3).map(|index| document.paragraph_text(paragraph(index)).unwrap().to_owned()).collect()
        };
        let values = |title: &str| -> [String; 6] {
            [title.to_owned(), "주제".to_owned(), "지은이".to_owned(), "키워드".to_owned(), "설명".to_owned(), "새 날짜".to_owned()]
        };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut opened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(texts(&opened), ["가옛제목나", "다날짜글라", "마바"], "{format:?}");
            let checkpoint = opened.checkpoint().unwrap();
            assert!(opened.set_document_summary(&values(" 새 제목\r\n둘째\t줄 ")).unwrap().changed, "{format:?}");
            // One line, as 필드 입력 puts it in; 날짜 shows the summary's 날짜 (12-17).
            assert_eq!(texts(&opened), ["가새 제목  둘째 줄나", "다새 날짜라", "마지은이바"], "{format:?}");
            let kinds: Vec<(FieldType, String, String)> = (0..3).flat_map(|index| opened.inner.paragraph_fields(paragraph(index))).collect();
            assert_eq!(kinds[0], (FieldType::Summary, "$title".to_owned(), "새 제목  둘째 줄".to_owned()), "{format:?}");
            assert_eq!(kinds[2], (FieldType::Summary, "$author".to_owned(), "지은이".to_owned()), "{format:?}");
            for again in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                if format == DocumentFormat::Hwpx && again == DocumentFormat::Hwp {
                    continue; // A file opened as HWPX keeps field parameters HWP cannot hold.
                }
                let saved = crate::open_document(&opened.encode(again).unwrap()).unwrap();
                assert_eq!(texts(&saved), texts(&opened), "{format:?} then {again:?}");
            }
            // The fields come back with the summary in one undo step.
            opened.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(texts(&opened), ["가옛제목나", "다날짜글라", "마바"], "{format:?}");
            assert_ne!(opened.document_summary().unwrap().values, values(" 새 제목\r\n둘째\t줄 "));
        }
        assert_eq!(summary_field_text("$etc", &values("")).as_deref(), Some("설명"));
        assert_eq!(summary_field_text("$keyword", &values("")).as_deref(), Some("키워드"));
        assert_eq!(summary_field_text("$date", &values("")).as_deref(), Some("새 날짜"));
        assert_eq!(summary_field_text("$when", &values("")), None);
    }

    #[test]
    fn user_info_fields_show_the_changed_user_info() {
        // 가[$UserName 옛 이름]나 / 다[$Company (empty)]라 / 마[$title 제목]바
        let mut document = document_with("가나");
        let paragraph = |index| BodyParagraph { section: 0, paragraph: index };
        let end = document.paragraph_text(paragraph(0)).unwrap().len();
        document.apply(crate::DocumentEdit::SplitParagraph { at: TextPosition { paragraph: paragraph(0), byte: end } }).unwrap();
        document.apply(crate::DocumentEdit::SplitParagraph { at: TextPosition { paragraph: paragraph(1), byte: 0 } }).unwrap();
        for (index, text) in [(1, "다라"), (2, "마바")] {
            let range = crate::TextRange { paragraph: paragraph(index), bytes: 0..0 };
            document.apply(crate::DocumentEdit::ReplaceText { range, replacement: text }).unwrap();
        }
        let user = |command: &str, shown: &str| FieldInput::UserInfo { command: command.into(), shown: shown.into() };
        let inputs = [user("$UserName", "옛 이름"), user("$Company", ""), FieldInput::Summary { command: "$title".into(), shown: "제목".into() }];
        for (index, input) in inputs.iter().enumerate() {
            let at = TextPosition { paragraph: paragraph(index), byte: "가".len() };
            document.inner.insert_field_input(at, input, false).unwrap();
        }
        let texts = |document: &crate::Document| -> Vec<String> {
            (0..3).map(|index| document.paragraph_text(paragraph(index)).unwrap().to_owned()).collect()
        };
        assert_eq!(texts(&document), ["가옛 이름나", "다라", "마제목바"]);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut opened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            let checkpoint = opened.checkpoint().unwrap();
            let shown = |command: &str| match command {
                "$UserName" => Some("시험 사용자".to_owned()),
                "$Company" => Some(" 시험\t회사 ".to_owned()),
                _ => None,
            };
            assert_eq!(opened.inner.refresh_user_info_fields(&shown), 2, "{format:?}");
            // One line; the 문서 요약 field is not a 사용자 정보 field and keeps its text.
            assert_eq!(texts(&opened), ["가시험 사용자나", "다시험 회사라", "마제목바"], "{format:?}");
            assert_eq!(opened.inner.refresh_user_info_fields(&shown), 0, "already shown");
            let saved = crate::open_document(&opened.encode(format).unwrap()).unwrap();
            assert_eq!(texts(&saved), texts(&opened), "{format:?}");
            let kinds = saved.inner.paragraph_fields(paragraph(0));
            assert!(kinds.contains(&(FieldType::UserInfo, "$UserName".to_owned(), "시험 사용자".to_owned())), "{kinds:?}");
            opened.restore_checkpoint(&checkpoint).unwrap();
            assert_eq!(texts(&opened), ["가옛 이름나", "다라", "마제목바"], "{format:?}");
        }
    }

    #[test]
    fn a_click_here_keeps_its_guide_memo_and_name() {
        let mut document = document_with("");
        let at = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 };
        let input = FieldInput::ClickHere { guide: "이름을 쓰세요".into(), memo: "성과 이름".into(), name: "성명".into() };
        assert_eq!(document.inner.insert_field_input(at, &input, true), Ok(at));
        let found = fields(&document);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, FieldType::ClickHere);
        let listed = document.inner.body_fields().unwrap();
        assert_eq!(listed.len(), 1);
    }

    #[test]
    fn line_breaks_and_unknown_commands_are_refused_without_a_change() {
        let mut document = document_with("본문");
        let at = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 };
        for input in [
            FieldInput::ClickHere { guide: "줄\n바꿈".into(), memo: String::new(), name: String::new() },
            FieldInput::UserInfo { command: "UserName".into(), shown: String::new() },
            FieldInput::Path { command: "$F".into(), shown: "a\tb".into() },
        ] {
            assert_eq!(document.inner.insert_field_input(at, &input, false), Err(EditDocumentError::InvalidRange));
        }
        assert!(fields(&document).is_empty());
        assert_eq!(document.paragraph_text(at.paragraph).unwrap(), "본문");
    }

    const SUNDAY_MORNING: LocalMoment = LocalMoment { year: 2026, month: 12, day: 13, weekday: 0, hour: 5, minute: 53 };
    const FRIDAY_EVENING: LocalMoment = LocalMoment { year: 2027, month: 3, day: 5, weekday: 5, hour: 21, minute: 7 };

    #[test]
    fn date_codes_show_what_hangul_shows_for_each_of_its_commands() {
        // Commands as Hangul 2024 writes them for its 15 날짜/시간 형식 rows (and the short form
        // before one is chosen), with the text it showed for them on 2026-12-13 at 5:53.
        let cases = [
            (":1년 2월 3일", "2026년 12월 13일", "2027년 3월 5일"),
            (r"\:1년 2월 3일;0;", "2026년 12월 13일", "2027년 3월 5일"),
            (r"\:1년 2월 3일 (6);0;", "2026년 12월 13일 (일)", "2027년 3월 5일 (금)"),
            (r"\:!년 2월 3일;0;", "26년 12월 13일", "27년 3월 5일"),
            (r"\:1. 2. 3.;0;", "2026. 12. 13.", "2027. 3. 5."),
            (r"\:!/02/03;0;", "26/12/13", "27/03/05"),
            (r"\:!-2-3 7 4\:05;0;", "26-12-13 오전 5:53", "27-3-5 오후 9:07"),
            (r"\:!-2-3 4\:05 +;0;", "26-12-13 5:53 A.M.", "27-3-5 9:07 P.M."),
            (r"\:1年 2月 3日;0;", "2026年 12月 13日", "2027年 3月 5日"),
            (r"\:1年 2月 3日 (~9);0;", "2026年 12月 13日 (日)", "2027年 3月 5日 (五)"),
            (r"\:1年 2月 3日 (~6);0;", "2026年 12月 13日 (日)", "2027年 3月 5日 (金)"),
            (r"\:!年 2月 3日;0;", "26年 12月 13日", "27年 3月 5日"),
            (r"D\:;0;", "2026년 12월 13일 일요일", "2027년 3월 5일 금요일"),
            (r"d\:;0;", "2026-12-13", "2027-03-05"),
            (r"T\:;0;", "5:53", "21:07"),
            (r"t\:;0;", "오전 5:53", "오후 9:07"),
        ];
        for (command, morning, evening) in cases {
            assert_eq!(date_code_text(command, SUNDAY_MORNING).as_deref(), Some(morning), "{command}");
            assert_eq!(date_code_text(command, FRIDAY_EVENING).as_deref(), Some(evening), "{command}");
        }
        // Commands it cannot read keep the stored text: other countries, unknown codes.
        for command in ["", "1년", r"\:1년;1;", r"X\:;0;", r"D\:1;0;", r"\:8;0;", r"\:~5;0;", r"\:1\"] {
            assert_eq!(date_code_text(command, SUNDAY_MORNING), None, "{command}");
        }
    }

    #[test]
    fn opening_refreshes_date_codes_but_not_the_written_date() {
        // Hangul 2024 opened a file whose 날짜/시간 코드 said 2020년 1월 1일 and showed today in each
        // code's format; 작성한 날짜 kept its text, and closing asked nothing (no change).
        // One field per paragraph: 가[작성한 날짜]나 / 다[YY/MM/DD 코드]라 / 마[첫 형식 코드]바.
        let mut document = document_with("가나");
        let paragraph = |index| BodyParagraph { section: 0, paragraph: index };
        let end = document.paragraph_text(paragraph(0)).unwrap().len();
        document.apply(crate::DocumentEdit::SplitParagraph { at: TextPosition { paragraph: paragraph(0), byte: end } }).unwrap();
        document.apply(crate::DocumentEdit::SplitParagraph { at: TextPosition { paragraph: paragraph(1), byte: 0 } }).unwrap();
        for (index, text) in [(1, "다라"), (2, "마바")] {
            let range = crate::TextRange { paragraph: paragraph(index), bytes: 0..0 };
            document.apply(crate::DocumentEdit::ReplaceText { range, replacement: text }).unwrap();
        }
        let stale = |command: &str, format: &str, shown: &str| FieldInput::Date {
            command: command.into(), format: format.into(), shown: shown.into(),
        };
        let inputs = [
            FieldInput::DocDate { command: r"\:1년 2월 3일;0;".into(), format: "YYYY년 M월 D일".into(), shown: "2020년 1월 1일".into() },
            stale(r"\:!/02/03;0;", "YY/MM/DD", "20/01/01"),
            stale(":1년 2월 3일", "YYYY년 M월 D일", "2020년 1월 1일"),
        ];
        for (index, input) in inputs.iter().enumerate() {
            let at = TextPosition { paragraph: paragraph(index), byte: "가".len() };
            document.inner.insert_field_input(at, input, false).unwrap();
        }
        let all = |document: &crate::Document| -> Vec<(FieldType, String, String)> {
            (0..3).flat_map(|index| document.inner.paragraph_fields(paragraph(index))).collect()
        };
        let properties = |document: &crate::Document| -> Vec<u32> {
            document.inner.core.document().sections[0].paragraphs.iter().flat_map(|owner| owner.controls.iter())
                .filter_map(|control| match control { Control::Field(field) => Some(field.properties), _ => None }).collect()
        };
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut opened = crate::open_document(&document.encode(format).unwrap()).unwrap();
            let stored = properties(&opened);
            assert_eq!(stored.len(), 3, "{format:?}");
            assert_eq!(opened.refresh_date_codes(SUNDAY_MORNING), 2, "{format:?}");
            let texts: Vec<String> = (0..3).map(|index| opened.paragraph_text(paragraph(index)).unwrap().to_owned()).collect();
            assert_eq!(texts, ["가2020년 1월 1일나", "다26/12/13라", "마2026년 12월 13일바"], "{format:?}");
            assert_eq!(all(&opened), vec![
                (FieldType::DocDate, r"\:1년 2월 3일;0;".to_owned(), "2020년 1월 1일".to_owned()),
                (FieldType::Date, r"\:!/02/03;0;".to_owned(), "26/12/13".to_owned()),
                (FieldType::Date, ":1년 2월 3일".to_owned(), "2026년 12월 13일".to_owned()),
            ], "{format:?}");
            assert_eq!(properties(&opened), stored, "the refresh changes only the text");
            assert_eq!(opened.refresh_date_codes(SUNDAY_MORNING), 0, "a second refresh finds nothing to change");
            // A file opened as HWPX keeps field parameters HWP cannot hold, so it saves as HWPX only.
            if format == DocumentFormat::Hwpx {
                let untouched = crate::open_document(&document.encode(format).unwrap()).unwrap();
                assert!(untouched.encode(DocumentFormat::Hwp).is_err(), "so does the same file before the refresh");
            }
            let resaves: &[DocumentFormat] = match format { DocumentFormat::Hwp => &[DocumentFormat::Hwp, DocumentFormat::Hwpx], _ => &[DocumentFormat::Hwpx] };
            for &again in resaves {
                let saved = crate::open_document(&opened.encode(again).unwrap()).unwrap();
                assert_eq!(all(&saved), all(&opened), "{format:?} then {again:?}");
            }
        }
    }

    /// Every DATE field of the document in model order: where it stands, its paragraph's text,
    /// its own text and its properties.
    fn date_codes_everywhere(document: &crate::Document) -> Vec<(&'static str, String, String, u32)> {
        fn paragraphs(list: &[Paragraph], place: &'static str, found: &mut Vec<(&'static str, String, String, u32)>) {
            for paragraph in list {
                for range in &paragraph.field_ranges {
                    if let Some(Control::Field(field)) = paragraph.controls.get(range.control_idx) {
                        if field.field_type == FieldType::Date {
                            let shown = paragraph.text.chars().skip(range.start_char_idx)
                                .take(range.end_char_idx - range.start_char_idx).collect();
                            found.push((place, paragraph.text.clone(), shown, field.properties));
                        }
                    }
                }
                for control in &paragraph.controls {
                    match control {
                        Control::Table(table) => table.cells.iter().for_each(|cell| paragraphs(&cell.paragraphs, "cell", found)),
                        Control::Shape(shape) => {
                            if let Some(text_box) = shape.drawing().and_then(|drawing| drawing.text_box.as_ref()) {
                                paragraphs(&text_box.paragraphs, "text box", found);
                            }
                        }
                        Control::Header(header) => paragraphs(&header.paragraphs, "header", found),
                        Control::Footer(footer) => paragraphs(&footer.paragraphs, "footer", found),
                        Control::Footnote(note) => paragraphs(&note.paragraphs, "footnote", found),
                        Control::Endnote(note) => paragraphs(&note.paragraphs, "endnote", found),
                        _ => {}
                    }
                }
            }
        }
        let mut found = Vec::new();
        for section in &document.inner.core.document().sections {
            paragraphs(&section.paragraphs, "body", &mut found);
        }
        found
    }

    /// Hangul 2024 put a 날짜/시간 코드 in the body, 머리말, 꼬리말, 각주, 미주, a table cell and a
    /// text box on 2026-12-13 and saved HWP and HWPX. Opened later with stale dates it showed the
    /// day it was opened in every one of them, and closing asked nothing (no change).
    #[test]
    fn opening_refreshes_date_codes_wherever_hangul_does() {
        let files: [(&str, &[u8]); 2] = [
            ("hwp", include_bytes!("../../tests/fixtures/hangul-date-code-places.hwp")),
            ("hwpx", include_bytes!("../../tests/fixtures/hangul-date-code-places.hwpx")),
        ];
        for (name, bytes) in files {
            let mut opened = crate::open_document(bytes).unwrap();
            let stored = date_codes_everywhere(&opened);
            let places: Vec<&str> = stored.iter().map(|(place, ..)| *place).collect();
            let mut sorted = places.clone();
            sorted.sort_unstable();
            assert_eq!(sorted, ["body", "cell", "endnote", "footer", "footnote", "header", "text box"], "{name}");
            assert!(stored.iter().all(|(_, _, shown, _)| shown == "2026년 12월 13일"), "{name}: {stored:?}");
            assert_eq!(opened.refresh_date_codes(SUNDAY_MORNING), 0, "{name}: the day it was saved");
            assert_eq!(opened.refresh_date_codes(FRIDAY_EVENING), 7, "{name}");
            let refreshed = date_codes_everywhere(&opened);
            let expected: Vec<_> = stored.iter().map(|(place, text, _, properties)| {
                (*place, text.replace("2026년 12월 13일", "2027년 3월 5일"), "2027년 3월 5일".to_owned(), *properties)
            }).collect();
            assert_eq!(refreshed, expected, "{name}: only the text changes");
            assert_eq!(opened.refresh_date_codes(FRIDAY_EVENING), 0, "{name}: nothing left to change");
            let formats: &[DocumentFormat] = if name == "hwp" { &[DocumentFormat::Hwp, DocumentFormat::Hwpx] } else { &[DocumentFormat::Hwpx] };
            for &format in formats {
                let saved = crate::open_document(&opened.encode(format).unwrap()).unwrap();
                assert_eq!(date_codes_everywhere(&saved), refreshed, "{name} saved as {format:?}");
            }
        }
    }

    /// Hangul 2024 opened its own file of [`opening_refreshes_date_codes_wherever_hangul_does`]
    /// with all seven 날짜/시간 코드 emptied (the field markers side by side, no text) from the
    /// command line and showed the day it was opened in each, between the markers, and closing
    /// asked nothing (no change). Jueony fills them the same way, and the text stays inside the
    /// field markers when saved. The HWP is Hangul's HWP with its fields emptied here.
    #[test]
    fn opening_fills_empty_date_codes_as_hangul_does() {
        let filled = crate::open_document(include_bytes!("../../tests/fixtures/hangul-date-code-places.hwpx")).unwrap();
        let expected = date_codes_everywhere(&filled);
        assert_eq!(expected.len(), 7);

        let mut emptied = crate::open_document(include_bytes!("../../tests/fixtures/hangul-date-code-places.hwp")).unwrap();
        fn empty(paragraphs: &mut [Paragraph]) {
            for paragraph in paragraphs {
                for index in 0..paragraph.field_ranges.len() {
                    let range = paragraph.field_ranges[index].clone();
                    if !matches!(paragraph.controls.get(range.control_idx), Some(Control::Field(field)) if field.field_type == FieldType::Date) {
                        continue;
                    }
                    paragraph.delete_text_at(range.start_char_idx, range.end_char_idx - range.start_char_idx);
                    paragraph.field_ranges[index].start_char_idx = range.start_char_idx;
                    paragraph.field_ranges[index].end_char_idx = range.start_char_idx;
                }
                for control in &mut paragraph.controls {
                    match control {
                        Control::Table(table) => table.cells.iter_mut().for_each(|cell| empty(&mut cell.paragraphs)),
                        Control::Shape(shape) => {
                            if let Some(text_box) = shape.drawing_mut().and_then(|drawing| drawing.text_box.as_mut()) {
                                empty(&mut text_box.paragraphs);
                            }
                        }
                        Control::Header(header) => empty(&mut header.paragraphs),
                        Control::Footer(footer) => empty(&mut footer.paragraphs),
                        Control::Footnote(note) => empty(&mut note.paragraphs),
                        Control::Endnote(note) => empty(&mut note.paragraphs),
                        _ => {}
                    }
                }
            }
        }
        let mut staged = emptied.inner.core.document().clone();
        for section in &mut staged.sections {
            empty(&mut section.paragraphs);
            section.raw_stream = None;
        }
        emptied.inner.core.set_document(staged);
        let hwp = emptied.encode(DocumentFormat::Hwp).unwrap();

        let files: [(&str, &[u8]); 2] = [
            ("hwpx", include_bytes!("../../tests/fixtures/hangul-date-code-empty.hwpx")),
            ("hwp", &hwp),
        ];
        for (name, bytes) in files {
            let mut opened = crate::open_document(bytes).unwrap();
            let stored = date_codes_everywhere(&opened);
            assert_eq!(stored.len(), 7, "{name}");
            assert!(stored.iter().all(|(_, _, shown, _)| shown.is_empty()), "{name}: {stored:?}");
            assert_eq!(opened.refresh_date_codes(SUNDAY_MORNING), 7, "{name}");
            let refreshed = date_codes_everywhere(&opened);
            // Each of the seven places holds one code: what Hangul's own file holds there.
            let wanted: Vec<_> = stored.iter().map(|(place, _, _, properties)| {
                let (_, text, shown, _) = expected.iter().find(|entry| entry.0 == *place).unwrap();
                (*place, text.clone(), shown.clone(), *properties)
            }).collect();
            assert_eq!(refreshed, wanted, "{name}: the text goes between the markers, nothing else changes");
            assert_eq!(opened.refresh_date_codes(SUNDAY_MORNING), 0, "{name}: nothing left to change");
            let formats: &[DocumentFormat] = if name == "hwp" { &[DocumentFormat::Hwp, DocumentFormat::Hwpx] } else { &[DocumentFormat::Hwpx] };
            for &format in formats {
                let bytes = opened.encode(format).unwrap();
                assert_eq!(date_codes_everywhere(&crate::open_document(&bytes).unwrap()), refreshed, "{name} saved as {format:?}");
                if format == DocumentFormat::Hwpx {
                    let section = ::rhwp::parser::hwpx::reader::HwpxReader::open(&bytes).unwrap().read_file("Contents/section0.xml").unwrap();
                    let inside = section.matches("2026년 12월 13일</hp:t><hp:ctrl><hp:fieldEnd ").count();
                    assert_eq!(inside, 7, "{name}: every date ends at its field's end marker");
                    assert_eq!(section.matches("</hp:fieldBegin></hp:ctrl><hp:ctrl><hp:fieldEnd ").count(), 0, "{name}: no field left empty");
                }
            }
        }
    }
}
