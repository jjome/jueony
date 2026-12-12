//! 필드 입력 (Hangul 2024's Ctrl+K,E): a 누름틀 with its 안내문, 메모 and 이름, or a 사용자 정보,
//! 문서 요약, 작성한 날짜 or 파일 이름/경로 field, written with the type, command and parameters
//! Hangul 2024 writes for each. The engine inserts only 누름틀, so the other fields start as an
//! empty 누름틀 that takes the shown text and then becomes the field.
use ::rhwp::model::control::{Control, Field, FieldType, Parameter, ParameterList};

use super::EngineDocument;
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
    /// What Hangul does to 날짜/시간 코드 when it opens a file: each body DATE field shows `now`
    /// in its command's format (작성한 날짜 and the other fields keep their text). The field
    /// keeps its properties. Returns how many fields changed; a field the core cannot rewrite
    /// keeps its stored text.
    pub(crate) fn refresh_date_codes(&mut self, now: LocalMoment) -> usize {
        let targets: Vec<(u32, usize, usize, String)> = self.core.collect_all_fields().into_iter()
            .filter(|info| info.field.field_type == FieldType::Date && info.location.nested_path.is_empty())
            .filter_map(|info| {
                let shown = date_code_text(&info.field.command, now)?;
                (shown != info.value && plain(&shown, 256))
                    .then_some((info.field.field_id, info.location.section_index, info.location.para_index, shown))
            })
            .collect();
        let mut kept = Vec::new();
        for (field_id, section, paragraph, shown) in targets {
            let properties = self.date_field(section, paragraph, field_id).map(|field| field.properties);
            if let Some(properties) = properties {
                if self.core.set_field_value_by_id(field_id, &shown).is_ok() {
                    kept.push((field_id, section, paragraph, properties));
                }
            }
        }
        // Filling a field marks it filled (bit 15); Hangul's refresh changes only the text.
        if kept.iter().any(|&(id, section, paragraph, properties)| {
            self.date_field(section, paragraph, id).is_some_and(|field| field.properties != properties)
        }) {
            let mut staged = self.core.document().clone();
            for &(id, section, paragraph, properties) in &kept {
                let owner = staged.sections.get_mut(section).and_then(|body| body.paragraphs.get_mut(paragraph));
                if let Some(owner) = owner {
                    for control in &mut owner.controls {
                        if let Control::Field(field) = control {
                            if field.field_id == id {
                                field.properties = properties;
                            }
                        }
                    }
                }
                if let Some(body) = staged.sections.get_mut(section) {
                    body.raw_stream = None;
                }
            }
            self.core.set_document(staged);
        }
        kept.len()
    }

    fn date_field(&self, section: usize, paragraph: usize, id: u32) -> Option<&Field> {
        let owner = self.core.document().sections.get(section)?.paragraphs.get(paragraph)?;
        owner.controls.iter().find_map(|control| match control {
            Control::Field(field) if field.field_id == id && field.field_type == FieldType::Date => Some(field),
            _ => None,
        })
    }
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
}
