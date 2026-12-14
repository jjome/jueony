//! 메일 머지 필드 넣기 (Hangul's Ctrl+K,M): a mail merge field showing `{{이름}}`, written as Hangul
//! 2024 writes a field made on its 필드 만들기 tab. The engine has no mail merge insertion, so an
//! empty 누름틀 goes in first, takes the `{{이름}}` text, and then becomes the mail merge field.
use ::rhwp::model::control::{Control, FieldType, Parameter, ParameterList};
use ::rhwp::model::paragraph::Paragraph;

use super::EngineDocument;
use crate::{BodyParagraph, CellTextPosition, DocumentFormat, EditDocumentError, TableAddress, TextPosition};

/// Where a mail merge field sits: a body paragraph, or a paragraph of a cell of a table that a
/// body paragraph holds (as Hangul's 필드 위치에 반영 fills them, in place).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FieldHome {
    Body(BodyParagraph),
    Cell { section: usize, parent: usize, control: usize, cell: usize, paragraph: usize },
}

impl FieldHome {
    fn section(self) -> usize {
        match self {
            FieldHome::Body(at) => at.section,
            FieldHome::Cell { section, .. } => section,
        }
    }

    /// The body paragraph that holds the field, directly or through its table.
    fn host(self) -> BodyParagraph {
        match self {
            FieldHome::Body(at) => at,
            FieldHome::Cell { section, parent, .. } => BodyParagraph { section, paragraph: parent },
        }
    }
}

/// A mail merge field as found: its home, its control, its first character, name and text.
struct FoundField {
    home: FieldHome,
    control: usize,
    start: usize,
    name: String,
    shown: String,
}

fn fields_in(paragraph: &Paragraph, home: FieldHome, found: &mut Vec<FoundField>) {
    for range in &paragraph.field_ranges {
        let Some(Control::Field(field)) = paragraph.controls.get(range.control_idx) else { continue };
        if field.field_type != FieldType::MailMerge {
            continue;
        }
        let shown = paragraph.text.chars().skip(range.start_char_idx).take(range.end_char_idx.saturating_sub(range.start_char_idx)).collect();
        found.push(FoundField { home, control: range.control_idx, start: range.start_char_idx, name: field.command.clone(), shown });
    }
}

fn home_paragraph(document: &mut ::rhwp::model::document::Document, home: FieldHome) -> Option<&mut Paragraph> {
    match home {
        FieldHome::Body(at) => document.sections.get_mut(at.section)?.paragraphs.get_mut(at.paragraph),
        FieldHome::Cell { section, parent, control, cell, paragraph } => {
            let host = document.sections.get_mut(section)?.paragraphs.get_mut(parent)?;
            let Some(Control::Table(table)) = host.controls.get_mut(control) else { return None };
            table.cells.get_mut(cell)?.paragraphs.get_mut(paragraph)
        }
    }
}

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

/// Hangul 2024's 주소록 필드 선택하기 list, in its order (12-15, its 메일 머지 필드 넣기 window with no
/// data chosen): each field's label and the Windows address book property Hangul stores for it. Every
/// property was read from a field Hangul 2024 put in, except 애칭's (`NICKNAME`, by its pattern).
pub const ADDRESS_BOOK_FIELDS: [(&str, &str); 25] = [
    ("표시", "DISPLAY_NAME"), ("성", "SURNAME"), ("이름", "GIVEN_NAME"), ("애칭", "NICKNAME"), ("직함", "TITLE"),
    ("회사", "COMPANY_NAME"), ("부서", "DEPARTMENT_NAME"), ("배우자", "SPOUSE_NAME"), ("휴대폰", "MOBILE_TELEPHONE_NUMBER"),
    ("호출기", "PAGER_TELEPHONE_NUMBER"), ("전자 우편", "EMAIL_ADDRESS"), ("집_국가/지역", "HOME_ADDRESS_COUNTRY"),
    ("집_시/도", "HOME_ADDRESS_STATE_OR_PROVINCE"), ("집_구/군/시", "HOME_ADDRESS_CITY"), ("집_주소", "HOME_ADDRESS_STREET"),
    ("집_전화", "HOME_TELEPHONE_NUMBER"), ("집_팩스", "HOME_FAX_NUMBER"), ("집_우편 번호", "HOME_ADDRESS_POSTAL_CODE"),
    ("회사_국가/지역", "BUSINESS_ADDRESS_COUNTRY"), ("회사_시/도", "BUSINESS_ADDRESS_STATE_OR_PROVINCE"),
    ("회사_구/군/시", "BUSINESS_ADDRESS_CITY"), ("회사_주소", "BUSINESS_ADDRESS_STREET"), ("회사_전화", "BUSINESS_TELEPHONE_NUMBER"),
    ("회사_팩스", "BUSINESS_FAX_NUMBER"), ("회사_우편 번호", "BUSINESS_ADDRESS_POSTAL_CODE"),
];

/// The command Hangul stores for the 주소록 field labelled `label`: the label, a line break and
/// its address book property.
pub fn address_book_command(label: &str) -> Option<String> {
    ADDRESS_BOOK_FIELDS.iter().find(|(shown, _)| !shown.is_empty() && *shown == label).map(|(shown, key)| format!("{shown}\n{key}"))
}

/// The 주소록 field a command names.
fn address_book_field(command: &str) -> Option<(&'static str, &'static str)> {
    let (label, key) = command.split_once('\n')?;
    let (label, key) = (label.trim_end_matches('\r'), key.trim_end_matches('\r'));
    ADDRESS_BOOK_FIELDS.iter().copied().find(|(shown, property)| !shown.is_empty() && *shown == label && *property == key)
}

/// A command 메일 머지 필드 넣기 writes: a name from 필드 만들기, or an 주소록 field's command.
pub(crate) fn valid_merge_command(command: &str) -> bool {
    address_book_field(command).is_some() || (valid_field_name(command) && command.trim() == command)
}

/// The name a mail merge field goes by and shows: its command's first line (an 주소록 field's label).
pub(crate) fn merge_name(command: &str) -> &str {
    command.split('\n').next().unwrap_or(command).trim_end_matches('\r')
}

/// The parameters Hangul writes in HWPX for a field from 필드 만들기 (USER_DEFINE) or from the
/// 주소록 list (WAB); HWP keeps only the command.
pub(super) fn hangul_parameters(command: &str) -> ParameterList {
    let text = |key: &str, value: &str| Parameter::String { name: Some(key.to_owned()), value: value.to_owned(), preserve_space: false };
    let mut items = vec![
        Parameter::Boolean { name: Some("Fiexde".to_owned()), value: true, lexical: Some("1".to_owned()) },
        Parameter::Integer { name: Some("Prop".to_owned()), value: 8 },
        text("Command", command),
    ];
    match address_book_field(command) {
        Some((label, key)) => {
            items.extend([text("FieldType", "WAB"), text("FieldValue", key)]);
            let shorter = address_value_ex(label);
            if !shorter.is_empty() {
                items.push(text("FieldValueEx", &shorter));
            }
        }
        None => items.extend([text("FieldType", "USER_DEFINE"), text("FieldValue", command)]),
    }
    ParameterList { name: Some(String::new()), items }
}

/// Hangul's `FieldValueEx` for an 주소록 field: its label without the last character, as Hangul
/// 2024 wrote it (12-15: 이름 → 이, 회사_우편 번호 → 회사_우편 번); 성 has none.
fn address_value_ex(label: &str) -> String {
    let count = label.chars().count();
    label.chars().take(count.saturating_sub(1)).collect()
}

impl EngineDocument {
    /// Every mail merge field in the body and in the cells of its tables, in order; a cell's
    /// field reports the body paragraph holding its table.
    pub(crate) fn mail_merge_fields(&self) -> Vec<MailMergeField> {
        self.found_mail_merge_fields().into_iter()
            .map(|found| MailMergeField { paragraph: found.home.host(), name: merge_name(&found.name).to_owned(), shown: found.shown })
            .collect()
    }

    fn found_mail_merge_fields(&self) -> Vec<FoundField> {
        let mut found = Vec::new();
        for (section_index, section) in self.core.document().sections.iter().enumerate() {
            for (paragraph_index, paragraph) in section.paragraphs.iter().enumerate() {
                fields_in(paragraph, FieldHome::Body(BodyParagraph { section: section_index, paragraph: paragraph_index }), &mut found);
                for (control, item) in paragraph.controls.iter().enumerate() {
                    let Control::Table(table) = item else { continue };
                    for (cell, cell_item) in table.cells.iter().enumerate() {
                        for (cell_paragraph, inner) in cell_item.paragraphs.iter().enumerate() {
                            let home = FieldHome::Cell { section: section_index, parent: paragraph_index, control, cell, paragraph: cell_paragraph };
                            fields_in(inner, home, &mut found);
                        }
                    }
                }
            }
        }
        found
    }

    /// Puts a mail merge field named `name` at `at` in a body table's cell, as
    /// [`Self::insert_mail_merge_field`] does in the body; returns the caret after it.
    pub(crate) fn insert_mail_merge_field_in_cell(&mut self, at: CellTextPosition, name: &str) -> Result<CellTextPosition, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, ParagraphNotFound, RecoveryFailed, UnsupportedContent};
        let name = name.trim();
        if !valid_merge_command(name) {
            return Err(InvalidRange);
        }
        let shown = format!("{{{{{}}}}}", merge_name(name));
        let TableAddress { anchor, control } = at.paragraph.table;
        let (cell, char_offset) = {
            let table = super::body_table(&self.core, at.paragraph.table).ok_or(ParagraphNotFound)?;
            let (index, cell) = super::unmerged_cell(table, at.paragraph.row, at.paragraph.column)?;
            let text = &cell.paragraphs.get(at.paragraph.paragraph).ok_or(ParagraphNotFound)?.text;
            (index, text.get(..at.byte).ok_or(InvalidRange)?.chars().count())
        };
        let home = FieldHome::Cell { section: anchor.section, parent: anchor.paragraph, control, cell, paragraph: at.paragraph.paragraph };
        let before = self.found_mail_merge_fields().len();
        let checkpoint = self.checkpoint().map_err(|_| EditFailed)?;
        let result = (|| -> Result<CellTextPosition, EditDocumentError> {
            let reply = self.atomic_edit(|core| {
                core.insert_click_here_field_at_in_cell(anchor.section, anchor.paragraph, control, cell, at.paragraph.paragraph, char_offset, false, "", "", "", true)
                    .map_err(|_| UnsupportedContent)
            })?;
            let reply: serde_json::Value = serde_json::from_str(&reply).map_err(|_| EditFailed)?;
            let field_id = reply["fieldId"].as_u64().and_then(|id| u32::try_from(id).ok()).ok_or(EditFailed)?;
            self.atomic_edit(|core| core.set_field_value_by_id(field_id, &shown).map(|_| ()).map_err(|_| UnsupportedContent))?;
            let mut staged = self.core.document().clone();
            let paragraph = home_paragraph(&mut staged, home).ok_or(EditFailed)?;
            let field = paragraph.controls.iter_mut().find_map(|item| match item {
                Control::Field(field) if field.field_id == field_id => Some(field),
                _ => None,
            }).ok_or(EditFailed)?;
            // As Hangul writes a field from 필드 만들기.
            field.field_type = FieldType::MailMerge;
            field.ctrl_id = MAIL_MERGE_CTRL_ID;
            field.command = name.to_owned();
            field.properties = 0x2;
            field.extra_properties = 0x8;
            field.ctrl_data_name = None;
            field.parameters = hangul_parameters(name);
            field.raw_parameters_xml = None;
            staged.sections[anchor.section].raw_stream = None;
            self.core.set_document(staged);
            let check = |candidate: &EngineDocument| -> Result<(), EditDocumentError> {
                let fields = candidate.found_mail_merge_fields();
                (fields.len() == before + 1 && fields.iter().any(|field| merge_name(&field.name) == merge_name(name) && field.shown == shown && field.home == home))
                    .then_some(()).ok_or(EditFailed)
            };
            check(self)?;
            for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
                check(&EngineDocument::open(&self.encode(format).map_err(|_| EditFailed)?).map_err(|_| EditFailed)?)?;
            }
            Ok(CellTextPosition { paragraph: at.paragraph, byte: at.byte + shown.len() })
        })();
        if result.is_err() && self.restore_checkpoint(&checkpoint).is_err() {
            return Err(RecoveryFailed);
        }
        self.discard_checkpoint(&checkpoint).map_err(|_| RecoveryFailed)?;
        result
    }

    /// Puts a mail merge field named `name` at `at`, showing `{{name}}`; returns the caret after
    /// it. It must survive HWP and HWPX saves, or nothing changes.
    pub(crate) fn insert_mail_merge_field(&mut self, at: TextPosition, name: &str) -> Result<TextPosition, EditDocumentError> {
        use EditDocumentError::{EditFailed, InvalidRange, RecoveryFailed, UnsupportedContent};
        let name = name.trim();
        if !valid_merge_command(name) {
            return Err(InvalidRange);
        }
        let shown = format!("{{{{{}}}}}", merge_name(name));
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
                (fields.len() == before + 1 && fields.iter().any(|field| field.name == merge_name(name) && field.shown == shown && field.paragraph == at.paragraph))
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
    /// Puts each mail merge field's value in its place as plain text, last field first; fields in
    /// the cells of body tables are filled in their cells.
    fn fill_mail_merge(&mut self, value: &dyn Fn(&str) -> String) -> Result<(), EditDocumentError> {
        use EditDocumentError::{EditFailed, UnsupportedContent};
        while let Some(found) = self.found_mail_merge_fields().pop() {
            // The engine removes only 누름틀 fields, so the field becomes one first.
            let mut staged = self.core.document().clone();
            let paragraph = home_paragraph(&mut staged, found.home).ok_or(EditFailed)?;
            let Some(Control::Field(field)) = paragraph.controls.get_mut(found.control) else { return Err(EditFailed) };
            field.field_type = FieldType::ClickHere;
            field.ctrl_id = CLICK_HERE_CTRL_ID;
            field.extra_properties = 0x09;
            staged.sections[found.home.section()].raw_stream = None;
            self.core.set_document(staged);
            let start = found.start;
            let filled: String = value(merge_name(&found.name)).chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
            match found.home {
                FieldHome::Body(at) => {
                    self.atomic_edit(|core| core.remove_field_at(at.section, at.paragraph, start).map(|_| ()).map_err(|_| UnsupportedContent))?;
                    let text = &self.core.document().sections[at.section].paragraphs[at.paragraph].text;
                    let byte = text.char_indices().nth(start).map_or(text.len(), |(index, _)| index);
                    if !filled.is_empty() {
                        self.apply(crate::DocumentEdit::ReplaceText { range: crate::TextRange { paragraph: at, bytes: byte..byte }, replacement: &filled })?;
                    }
                }
                FieldHome::Cell { section, parent, control, cell, paragraph } => {
                    self.atomic_edit(|core| {
                        core.remove_field_at_in_cell(section, parent, control, cell, paragraph, start, false).map(|_| ()).map_err(|_| UnsupportedContent)
                    })?;
                    if !filled.is_empty() {
                        self.atomic_edit(|core| {
                            core.insert_text_in_cell_native(section, parent, control, cell, paragraph, start, &filled).map(|_| ()).map_err(|_| UnsupportedContent)
                        })?;
                    }
                }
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

    /// A field from 주소록 필드 선택하기, as Hangul 2024 wrote one (12-15): the command is the label,
    /// a line break and the address book property; HWPX names it a WAB field and it shows the label.
    #[test]
    fn an_address_book_field_is_written_as_hangul_writes_it() {
        use super::{ADDRESS_BOOK_FIELDS, address_book_command, merge_name, valid_merge_command};
        use ::rhwp::model::control::{Control, Parameter};
        assert_eq!(ADDRESS_BOOK_FIELDS[0].0, "표시");
        assert_eq!(ADDRESS_BOOK_FIELDS[24].0, "회사_우편 번호");
        let command = address_book_command("이름").unwrap();
        assert_eq!(command, "이름\nGIVEN_NAME");
        assert!(valid_merge_command(&command) && valid_merge_command("성명"));
        assert!(!valid_merge_command("이름\nSURNAME") && !valid_merge_command("가\n나") && !valid_merge_command(" 성명"));
        assert_eq!(merge_name("이름\r\nGIVEN_NAME"), "이름");
        assert_eq!(address_book_command("없는 필드"), None);
        let mut doc = new_document(NewDocument::default()).unwrap();
        let start = TextPosition { paragraph: BodyParagraph { section: 0, paragraph: 0 }, byte: 0 };
        doc.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: start.paragraph, bytes: 0..0 }, replacement: "님께" }).unwrap();
        let after = doc.insert_mail_merge_field(start, &command).unwrap();
        assert_eq!(after.byte, "{{이름}}".len());
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&doc.encode(format).unwrap()).unwrap();
            let fields = reopened.mail_merge_fields();
            assert_eq!((fields[0].name.as_str(), fields[0].shown.as_str()), ("이름", "{{이름}}"), "{format:?}");
            let paragraph = &reopened.inner.core.document().sections[0].paragraphs[0];
            let Some(Control::Field(field)) = paragraph.controls.iter().find(|item| matches!(item, Control::Field(_))) else { panic!("{format:?}") };
            assert_eq!(field.command.lines().collect::<Vec<_>>(), ["이름", "GIVEN_NAME"], "{format:?}");
            if format == DocumentFormat::Hwpx {
                let value = |key: &str| field.parameters.items.iter().find_map(|item| match item {
                    Parameter::String { name: Some(name), value, .. } if name == key => Some(value.clone()),
                    _ => None,
                });
                assert_eq!(value("FieldType").as_deref(), Some("WAB"));
                assert_eq!(value("FieldValue").as_deref(), Some("GIVEN_NAME"));
                assert_eq!(value("FieldValueEx").as_deref(), Some("이"));
                assert_eq!(super::address_value_ex("회사_우편 번호"), "회사_우편 번");
                assert_eq!(super::hangul_parameters("성\nSURNAME").items.len(), 5, "성 has no FieldValueEx");
            }
            // 메일 머지 만들기 fills it by its label.
            let merged = reopened.mail_merge(&[vec![("이름".to_owned(), "김철수".to_owned())]]).unwrap();
            assert_eq!(merged.paragraph_text(start.paragraph).unwrap(), "김철수님께", "{format:?}");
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

    /// The text of every cell paragraph of the first section's body tables, in order.
    fn cell_texts(document: &crate::Document) -> Vec<String> {
        let mut texts = Vec::new();
        for paragraph in &document.inner.core.document().sections[0].paragraphs {
            for item in &paragraph.controls {
                if let ::rhwp::model::control::Control::Table(table) = item {
                    texts.extend(table.cells.iter().flat_map(|cell| cell.paragraphs.iter().map(|inner| inner.text.clone())));
                }
            }
        }
        texts
    }

    /// Writes an HWP with field 1 in the body and field 2 in a table cell, for merging in Hangul
    /// with a data file in its numbered layout. Runs only when JUEONY_MERGE_CELL_SAMPLE names the
    /// output file.
    #[test]
    fn write_a_cell_field_sample_for_hangul() {
        use crate::{CellParagraph, CellTextPosition, CellTextRange};
        let Some(out) = std::env::var_os("JUEONY_MERGE_CELL_SAMPLE") else { return };
        let mut doc = new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        doc.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "님께" }).unwrap();
        let end = doc.paragraph_text(first).unwrap().len();
        doc.apply(DocumentEdit::InsertTable { at: TextPosition { paragraph: first, byte: end }, rows: 1, columns: 2 }).unwrap();
        let table = [first, BodyParagraph { section: 0, paragraph: 1 }].into_iter()
            .find_map(|paragraph| doc.tables_in_paragraph(paragraph).ok().and_then(|tables| tables.first().copied()))
            .expect("the table");
        let cell = |column| CellParagraph { table, row: 0, column, paragraph: 0 };
        doc.replace_cell_text(CellTextRange { paragraph: cell(0), bytes: 0..0 }, "주소").unwrap();
        doc.insert_mail_merge_field(TextPosition { paragraph: first, byte: 0 }, "1").unwrap();
        doc.insert_mail_merge_field_in_cell(CellTextPosition { paragraph: cell(1), byte: 0 }, "2").unwrap();
        std::fs::write(out, doc.encode(DocumentFormat::Hwp).unwrap()).unwrap();
    }

    /// Hangul fills a field in a table cell in its cell (도움말: 필드 위치에 반영).
    #[test]
    fn a_field_in_a_table_cell_is_filled_in_its_cell() {
        use crate::{CellParagraph, CellTextPosition, CellTextRange};
        let mut doc = new_document(NewDocument::default()).unwrap();
        let first = BodyParagraph { section: 0, paragraph: 0 };
        doc.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: first, bytes: 0..0 }, replacement: "님께" }).unwrap();
        let end = doc.paragraph_text(first).unwrap().len();
        doc.apply(DocumentEdit::InsertTable { at: TextPosition { paragraph: first, byte: end }, rows: 1, columns: 2 }).unwrap();
        let table = [first, BodyParagraph { section: 0, paragraph: 1 }].into_iter()
            .find_map(|paragraph| doc.tables_in_paragraph(paragraph).ok().and_then(|tables| tables.first().copied()))
            .expect("the table");
        let cell = |column| CellParagraph { table, row: 0, column, paragraph: 0 };
        doc.replace_cell_text(CellTextRange { paragraph: cell(0), bytes: 0..0 }, "주소").unwrap();
        doc.insert_mail_merge_field(TextPosition { paragraph: first, byte: 0 }, "이름").unwrap();
        assert_eq!(doc.insert_mail_merge_field_in_cell(CellTextPosition { paragraph: cell(1), byte: 0 }, "a}"), Err(EditDocumentError::InvalidRange));
        let after = doc.insert_mail_merge_field_in_cell(CellTextPosition { paragraph: cell(1), byte: 0 }, "주소").unwrap();
        assert_eq!(after.byte, "{{주소}}".len());
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&doc.encode(format).unwrap()).unwrap();
            let names: Vec<String> = reopened.mail_merge_fields().into_iter().map(|field| field.name).collect();
            assert_eq!(names, vec!["이름".to_owned(), "주소".to_owned()], "{format:?}");
            assert_eq!(cell_texts(&reopened), vec!["주소".to_owned(), "{{주소}}".to_owned()], "{format:?}");
        }
        let records = vec![
            vec![("이름".to_owned(), "김철수".to_owned()), ("주소".to_owned(), "서울".to_owned())],
            vec![("이름".to_owned(), "이영희".to_owned()), ("주소".to_owned(), "부산".to_owned())],
        ];
        let merged = doc.mail_merge(&records).unwrap();
        assert!(merged.mail_merge_fields().is_empty(), "every field is filled");
        let cells = cell_texts;
        let expected: Vec<String> = ["주소", "서울", "주소", "부산"].iter().map(|text| (*text).to_owned()).collect();
        assert_eq!(cells(&merged), expected);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let reopened = open_document(&merged.encode(format).unwrap()).unwrap();
            assert_eq!(cells(&reopened), expected, "{format:?}");
            assert!(reopened.mail_merge_fields().is_empty(), "{format:?}");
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
