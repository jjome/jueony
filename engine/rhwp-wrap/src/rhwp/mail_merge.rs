//! 메일 머지 필드 넣기 (Hangul's Ctrl+K,M): a mail merge field showing `{{이름}}`, written as Hangul
//! 2024 writes a field made on its 필드 만들기 tab. The engine has no mail merge insertion, so an
//! empty 누름틀 goes in first, takes the `{{이름}}` text, and then becomes the mail merge field.
use ::rhwp::model::control::{Control, FieldType, Parameter, ParameterList};

use super::EngineDocument;
use crate::{BodyParagraph, DocumentFormat, EditDocumentError, TextPosition};

/// HWP's control id for a mail merge field ("%mmr").
const MAIL_MERGE_CTRL_ID: u32 = 0x256d_6d67;

/// A 메일 머지 field in a body paragraph: its name and the text it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MailMergeField {
    pub paragraph: BodyParagraph,
    pub name: String,
    pub shown: String,
}

/// A name Hangul's 필드 만들기 takes: some text, without line breaks, tabs or braces.
pub(crate) fn valid_field_name(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty() && name.chars().count() <= 64 && !name.chars().any(|ch| ch.is_control() || ch == '{' || ch == '}')
}

/// The parameters Hangul writes in HWPX for a field from 필드 만들기; HWP keeps only the name.
pub(super) fn hangul_parameters(name: &str) -> ParameterList {
    let text = |key: &str, value: &str| Parameter::String { name: Some(key.to_owned()), value: value.to_owned(), preserve_space: false };
    ParameterList {
        name: Some(String::new()),
        items: vec![
            Parameter::Boolean { name: Some("Fiexde".to_owned()), value: true, lexical: Some("1".to_owned()) },
            Parameter::Integer { name: Some("Prop".to_owned()), value: 8 },
            text("Command", name),
            text("FieldType", "USER_DEFINE"),
            text("FieldValue", name),
        ],
    }
}

impl EngineDocument {
    /// Every mail merge field in the body, in order.
    pub(crate) fn mail_merge_fields(&self) -> Vec<MailMergeField> {
        let mut found = Vec::new();
        for (section_index, section) in self.core.document().sections.iter().enumerate() {
            for (paragraph_index, paragraph) in section.paragraphs.iter().enumerate() {
                for range in &paragraph.field_ranges {
                    let Some(Control::Field(field)) = paragraph.controls.get(range.control_idx) else { continue };
                    if field.field_type != FieldType::MailMerge {
                        continue;
                    }
                    let shown: String = paragraph.text.chars().skip(range.start_char_idx).take(range.end_char_idx.saturating_sub(range.start_char_idx)).collect();
                    found.push(MailMergeField {
                        paragraph: BodyParagraph { section: section_index, paragraph: paragraph_index },
                        name: field.command.clone(),
                        shown,
                    });
                }
            }
        }
        found
    }

    /// Puts a mail merge field named `name` at `at`, showing `{{name}}`; returns the caret after
    /// it. It must survive HWP and HWPX saves, or nothing changes.
    pub(crate) fn insert_mail_merge_field(&mut self, at: TextPosition, name: &str) -> Result<TextPosition, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        if !valid_field_name(name) {
            return Err(InvalidRange);
        }
        let name = name.trim();
        let shown = format!("{{{{{name}}}}}");
        let BodyParagraph { section, paragraph } = at.paragraph;
        let text = &self.core.document().sections.get(section).ok_or(InvalidRange)?.paragraphs.get(paragraph).ok_or(InvalidRange)?.text;
        let char_offset = text.get(..at.byte).ok_or(InvalidRange)?.chars().count();
        let before = self.mail_merge_fields().len();
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| -> Result<TextPosition, EditDocumentError> {
            let reply = self.atomic_edit(|core| {
                core.insert_click_here_field_at(section, paragraph, char_offset, "", "", "", true).map_err(|_| UnsupportedContent)
            })?;
            let reply: serde_json::Value = serde_json::from_str(&reply).map_err(|_| EditFailed)?;
            let field_id = reply["fieldId"].as_u64().and_then(|id| u32::try_from(id).ok()).ok_or(EditFailed)?;
            let address = self.body_fields().map_err(|_| UnsupportedContent)?.into_iter()
                .find(|field| field.address.field_id == field_id).ok_or(EditFailed)?.address;
            self.replace_body_field_value(address, &shown).map_err(|_| UnsupportedContent)?;
            let mut staged = self.core.document().clone();
            let body = staged.sections.get_mut(section).ok_or(EditFailed)?;
            let Some(Control::Field(field)) = body.paragraphs.get_mut(paragraph).and_then(|p| p.controls.get_mut(address.control)) else {
                return Err(EditFailed);
            };
            // As Hangul writes a field from 필드 만들기.
            field.field_type = FieldType::MailMerge;
            field.ctrl_id = MAIL_MERGE_CTRL_ID;
            field.command = name.to_owned();
            field.properties = 0x2;
            field.extra_properties = 0x8;
            field.ctrl_data_name = None;
            field.parameters = hangul_parameters(name);
            field.raw_parameters_xml = None;
            body.raw_stream = None;
            self.core.set_document(staged);
            let check = |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
                let fields = candidate.mail_merge_fields();
                (fields.len() == before + 1 && fields.iter().any(|field| field.name == name && field.shown == shown && field.paragraph == at.paragraph))
                    .then_some(()).ok_or(EditFailed)
            };
            check(self)?;
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                check(&EngineDocument::open(&self.encode(format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?)?;
            }
            let text = &self.core.document().sections[section].paragraphs[paragraph].text;
            let end = text.find(&shown).map(|start| start + shown.len()).ok_or(EditFailed)?;
            Ok(TextPosition { paragraph: at.paragraph, byte: end.max(at.byte) })
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result
    }
}

impl EngineDocument {
    /// The last mail merge field in the body: (paragraph, its control, its first character, name).
    fn last_mail_merge_field(&self) -> Option<(BodyParagraph, usize, usize, String)> {
        let mut last = None;
        for (section_index, section) in self.core.document().sections.iter().enumerate() {
            for (paragraph_index, paragraph) in section.paragraphs.iter().enumerate() {
                for range in &paragraph.field_ranges {
                    if let Some(Control::Field(field)) = paragraph.controls.get(range.control_idx) {
                        if field.field_type == FieldType::MailMerge {
                            last = Some((BodyParagraph { section: section_index, paragraph: paragraph_index }, range.control_idx, range.start_char_idx, field.command.clone()));
                        }
                    }
                }
            }
        }
        last
    }

    /// Puts each mail merge field's value in its place as plain text, last field first.
    fn fill_mail_merge(&mut self, value: &dyn Fn(&str) -> String) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, UnsupportedContent};
        while let Some((at, control, start, name)) = self.last_mail_merge_field() {
            // The engine removes only 누름틀 fields, so the field becomes one first.
            let mut staged = self.core.document().clone();
            let body = &mut staged.sections[at.section];
            let Some(Control::Field(field)) = body.paragraphs[at.paragraph].controls.get_mut(control) else { return Err(EditFailed) };
            field.field_type = FieldType::ClickHere;
            field.ctrl_id = CLICK_HERE_CTRL_ID;
            field.extra_properties = 0x09;
            body.raw_stream = None;
            self.core.set_document(staged);
            self.atomic_edit(|core| core.remove_field_at(at.section, at.paragraph, start).map(|_| ()).map_err(|_| UnsupportedContent))?;
            let text = &self.core.document().sections[at.section].paragraphs[at.paragraph].text;
            let byte = text.char_indices().nth(start).map_or(text.len(), |(index, _)| index);
            let filled: String = value(&name).chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
            if !filled.is_empty() {
                self.apply(crate::DocumentEdit::ReplaceText { range: crate::TextRange { paragraph: at, bytes: byte..byte }, replacement: &filled })?;
            }
        }
        Ok(())
    }
}

impl EngineDocument {
    /// A page 새 번호 starting at `start` at the very beginning of `target`. A merged record's
    /// first paragraph keeps marks from the field it filled, which the caret-level 새 번호로 시작
    /// refuses; at the paragraph's first character no field text can be split.
    fn restart_page_numbers(&mut self, target: BodyParagraph, start: u16) -> Result<(), EditDocumentError> {
        use ::rhwp::model::control::AutoNumberType;
        use EditDocumentError::EditFailed;
        let links = super::control_codes::field_ids(&self.core, target);
        self.atomic_edit(|core| {
            let response = core.insert_new_number_native(target.section, target.paragraph, 0, start).map_err(|_| EditFailed)?;
            let index: usize = response.split("\"controlIdx\":").nth(1)
                .and_then(|rest| rest.split(|c: char| !c.is_ascii_digit()).next())
                .and_then(|digits| digits.parse().ok())
                .ok_or(EditFailed)?;
            let paragraph = core.document_mut().sections.get_mut(target.section)
                .and_then(|section| section.paragraphs.get_mut(target.paragraph))
                .ok_or(EditFailed)?;
            match paragraph.controls.get_mut(index) {
                Some(Control::NewNumber(number)) if number.number == start => number.number_type = AutoNumberType::Page,
                _ => return Err(EditFailed),
            }
            super::control_codes::repoint_field_ranges(core, target, &links)?;
            Ok(())
        })?;
        Ok(())
    }
}

/// HWP's control id for a 누름틀 ("%clk").
const CLICK_HERE_CTRL_ID: u32 = 0x2563_6c6b;

impl crate::Document {
    /// 메일 머지 만들기: one copy of the document per record, each field replaced by the record's
    /// value for its name (empty when the record has none), joined with page breaks. Page
    /// numbers run on across the records, as with Hangul's 쪽 번호 잇기.
    pub fn mail_merge(&self, records: &[Vec<(String, String)>]) -> Result<crate::Document, EditDocumentError> {
        self.mail_merge_with(records, true)
    }

    /// As [`Self::mail_merge`]. Without `continue_pages` (Hangul's 쪽 번호 잇기 off) each record
    /// after the first starts with a 새 번호 for pages, so every record's pages are numbered from
    /// the number the document's own first page shows.
    pub fn mail_merge_with(&self, records: &[Vec<(String, String)>], continue_pages: bool) -> Result<crate::Document, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange};
        if records.is_empty() || self.inner.mail_merge_fields().is_empty() {
            return Err(InvalidRange);
        }
        let first_number = self.printed_page_numbers().and_then(|numbers| numbers.first().copied()).unwrap_or(1);
        let first_number = u16::try_from(first_number).unwrap_or(1).max(1);
        let source = self.encode(DocumentFormat::Hwpx).map_err(|_| EditFailed)?;
        let mut merged: Option<crate::Document> = None;
        let mut record_starts = Vec::new();
        for record in records {
            let mut copy = crate::open_document(&source).map_err(|_| EditFailed)?;
            copy.inner.fill_mail_merge(&|name| {
                record.iter().find(|(field, _)| field.trim() == name).map(|(_, value)| value.clone()).unwrap_or_default()
            })?;
            match merged.as_mut() {
                None => merged = Some(copy),
                Some(document) => {
                    let sections = &document.inner.core.document().sections;
                    let section = sections.len() - 1;
                    let paragraph = sections[section].paragraphs.len() - 1;
                    let end = sections[section].paragraphs[paragraph].text.len();
                    let at = TextPosition { paragraph: BodyParagraph { section, paragraph }, byte: end };
                    let broken = document.insert_page_break(at)?;
                    let caret = broken.insertion_end.ok_or(EditFailed)?;
                    document.insert_document(caret, &copy.encode(DocumentFormat::Hwpx).map_err(|_| EditFailed)?)?;
                    record_starts.push(caret.paragraph);
                }
            }
        }
        let mut merged = merged.ok_or(EditFailed)?;
        if !continue_pages {
            // Hangul puts a [새 번호] on each record's first page. They go in last: a page break
            // refuses a paragraph that holds one, and a one-paragraph record's paragraph is
            // where the next record's page break goes.
            for start in record_starts {
                merged.inner.restart_page_numbers(start, first_number)?;
            }
        }
        Ok(merged)
    }
}

#[cfg(test)]
mod tests {
    use super::valid_field_name;
    use crate::{BodyParagraph, DocumentEdit, DocumentFormat, EditDocumentError, NewDocument, TextPosition, TextRange, new_document, open_document};

    #[test]
    fn a_mail_merge_field_survives_both_formats() {
        assert!(valid_field_name("이름"));
        assert!(!valid_field_name(" "));
        assert!(!valid_field_name("a{b}"));
        let mut doc = new_document(NewDocument::default()).unwrap();
        let start = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 };
        doc.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: start.paragraph, bytes: 0..0 }, replacement: "님께" }).unwrap();
        assert_eq!(doc.insert_mail_merge_field(start, "a}"), Err(EditDocumentError::InvalidRange));
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut copy = open_document(&doc.encode(format).unwrap()).unwrap();
            let after = copy.insert_mail_merge_field(start, "이름").unwrap();
            assert_eq!(after.byte, "{{이름}}".len(), "{format:?}");
            let reopened = open_document(&copy.encode(format).unwrap()).unwrap();
            let fields = reopened.mail_merge_fields();
            assert_eq!(fields.len(), 1, "{format:?}");
            assert_eq!((fields[0].name.as_str(), fields[0].shown.as_str()), ("이름", "{{이름}}"), "{format:?}");
            assert_eq!(reopened.paragraph_text(start.paragraph).unwrap(), "{{이름}}님께", "{format:?}");
        }
    }
}

#[cfg(test)]
mod merge_tests {
    use crate::{BodyParagraph, DocumentEdit, DocumentFormat, EditDocumentError, NewDocument, TextPosition, TextRange, new_document, open_document};

    #[test]
    fn a_mail_merge_makes_one_page_per_record() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let start = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 };
        doc.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: start.paragraph, bytes: 0..0 }, replacement: "님, 안녕하세요" }).unwrap();
        let records = vec![vec![("이름".to_owned(), "김철수".to_owned())], vec![("이름".to_owned(), "이영희".to_owned())]];
        assert_eq!(doc.mail_merge(&records).err(), Some(EditDocumentError::InvalidRange), "no fields yet");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut copy = open_document(&doc.encode(format).unwrap()).unwrap();
            copy.insert_mail_merge_field(start, "이름").unwrap();
            let merged = copy.mail_merge(&records).unwrap();
            assert!(merged.mail_merge_fields().is_empty(), "{format:?}");
            let texts: Vec<String> = merged.inner.core.document().sections[0].paragraphs.iter()
                .map(|paragraph| paragraph.text.clone())
                .filter(|text| !text.is_empty()).collect();
            assert_eq!(texts, vec!["김철수님, 안녕하세요".to_owned(), "이영희님, 안녕하세요".to_owned()], "{format:?}");
            for saved in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                assert!(open_document(&merged.encode(saved).unwrap()).is_ok(), "{format:?} saved as {saved:?}");
            }
        }
    }

    #[test]
    fn page_numbers_run_on_or_restart_per_record() {
        let mut doc = new_document(NewDocument::default()).unwrap();
        let start = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 };
        doc.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: start.paragraph, bytes: 0..0 }, replacement: "님께" }).unwrap();
        doc.insert_mail_merge_field(start, "이름").unwrap();
        let records: Vec<Vec<(String, String)>> = ["가", "나", "다"].iter().map(|name| vec![("이름".to_owned(), (*name).to_owned())]).collect();
        let running = doc.mail_merge_with(&records, true).unwrap();
        assert_eq!(running.printed_page_numbers(), Some(vec![1, 2, 3]), "쪽 번호 잇기");
        let restarted = doc.mail_merge_with(&records, false).unwrap();
        assert_eq!(restarted.printed_page_numbers(), Some(vec![1, 1, 1]), "a 새 번호 on each record");
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&restarted.encode(format).unwrap()).unwrap();
            assert_eq!(reopened.printed_page_numbers(), Some(vec![1, 1, 1]), "{format:?}");
        }
    }
}
