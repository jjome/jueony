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
}
