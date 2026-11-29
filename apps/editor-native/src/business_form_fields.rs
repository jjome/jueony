use std::{collections::BTreeMap, fmt, ops::Range, sync::Arc};

use super::{BusinessFormTemplate, FormReview};
use crate::{DocumentFormat, DocumentVersion, Jueony, Paragraph, ReplaceText, TextRange};
use crate::file_storage::FileBinding;

const MAX_FIELDS: usize = 30;
const MAX_VALUE_UNITS: usize = 180;
const MAX_PARAGRAPH_UNITS: usize = 4_000;
const MAX_TEXT_UNITS: usize = 16_000;

#[derive(Debug)]
pub struct BodyFormError(String);

impl BodyFormError {
    fn new(message: impl Into<String>) -> Self { Self(message.into()) }

    fn document() -> Self { Self::new("일반 본문 양식과 사본의 문단을 확인하세요.") }
}

impl fmt::Display for BodyFormError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result { output.write_str(&self.0) }
}

impl std::error::Error for BodyFormError {}

pub struct BodyFormFields {
    source: Arc<FileBinding>,
    editor: Jueony,
    version: DocumentVersion,
    rows: Vec<String>,
    fields: BTreeMap<String, bool>,
    markers: Vec<Marker>,
}

struct Marker {
    field: String,
    row: usize,
    bytes: Range<usize>,
}

pub struct BodyFormFieldReview {
    review: FormReview,
    before: String,
    after: String,
}

impl BodyFormFieldReview {
    pub fn text(&self) -> (&str, &str) { (&self.before, &self.after) }

    pub fn approve(self) -> super::ApprovedForm { self.review.approve() }
}

impl BusinessFormTemplate {
    pub fn discover_body_fields(self) -> Result<BodyFormFields, BodyFormError> {
        self.source.validate_format(&self.bytes).map_err(|_| BodyFormError::document())?;
        let mut editor = crate::open();
        let version = editor.open_document(&self.bytes).map_err(|_| BodyFormError::document())?;
        let rows = plain_rows(&editor, version)?;
        let mut fields = BTreeMap::new();
        let mut markers = Vec::new();
        for (row, text) in rows.iter().enumerate() {
            for (field, narrative, bytes) in discover_markers(text)? {
                if fields.insert(field.to_owned(), narrative).is_some_and(|prior| prior != narrative) {
                    return Err(BodyFormError::new(format!("같은 항목 ‘{field}’에는 같은 표기법을 쓰세요.")));
                }
                let paragraph = Paragraph { section: 0, index: row };
                // Native replacements inherit the preceding run, or the first surviving
                // run at paragraph start. Check that run along with the exact marker.
                let start = text[..bytes.start].char_indices().next_back().map_or(bytes.start, |(start, _)| start);
                let end = if bytes.start == 0 {
                    text[bytes.end..].chars().next().map_or(bytes.end, |next| bytes.end + next.len_utf8())
                } else {
                    bytes.end
                };
                if !editor.body_range_has_single_character_shape(version, TextRange { paragraph, bytes: start..end })
                    .map_err(|_| BodyFormError::document())?
                {
                    return Err(BodyFormError::new(format!("항목 ‘{field}’과 입력 위치의 글자 모양을 일치시키세요.")));
                }
                markers.push(Marker { field: field.into(), row, bytes });
            }
        }
        if fields.is_empty() { return Err(BodyFormError::new("일반 본문에서 {{항목}} 또는 {{본문:항목}}을 찾지 못했습니다.")); }
        if fields.len() > MAX_FIELDS { return Err(BodyFormError::new("양식에 서로 다른 입력 항목을 30개까지 사용할 수 있습니다.")); }
        Ok(BodyFormFields { source: self.source, editor, version, rows, fields, markers })
    }
}

impl BodyFormFields {
    pub fn format(&self) -> DocumentFormat { self.source.format() }

    pub fn value_lines(&self) -> String {
        self.fields.keys().map(|field| format!("{field}=")).collect::<Vec<_>>().join("\r\n")
    }

    pub fn verify_source(&self) -> Result<(), BodyFormError> {
        self.source.verify_source().map_err(|_| BodyFormError::new("검토한 양식 원본이 변경되었습니다. 파일을 다시 선택하세요."))
    }

    pub fn parse_values(&self, source: &str) -> Result<BTreeMap<String, String>, BodyFormError> {
        let mut values = BTreeMap::new();
        for line in source.lines().filter(|line| !line.is_empty()) {
            let (name, value) = line.split_once('=').ok_or_else(|| BodyFormError::new("한 줄에 항목=값으로 입력하세요."))?;
            if values.insert(name.to_owned(), value.trim().to_owned()).is_some() {
                return Err(BodyFormError::new(format!("항목 ‘{name}’의 값을 한 번만 입력하세요.")));
            }
        }
        self.validate_values(&values)?;
        Ok(values)
    }

    pub fn preview(mut self, values: &BTreeMap<String, String>) -> Result<BodyFormFieldReview, BodyFormError> {
        self.verify_source()?;
        self.validate_values(values)?;
        let before = self.rows.join("\r\n");
        let mut expected = self.rows;
        let mut edits = Vec::with_capacity(self.markers.len());
        for marker in self.markers.iter().rev() {
            let replacement = values[&marker.field].as_str();
            expected[marker.row].replace_range(marker.bytes.clone(), replacement);
            edits.push(ReplaceText { version: self.version,
                range: TextRange { paragraph: Paragraph { section: 0, index: marker.row }, bytes: marker.bytes.clone() },
                replacement,
            });
        }
        check_row_sizes(&expected)?;
        let version = self.editor.replace_text_batch(self.version, edits).map_err(|_| BodyFormError::document())?;
        let encoded = self.editor.encode_document(version, self.source.format()).map_err(|_| BodyFormError::document())?;
        let mut reopened = crate::open();
        let saved = reopened.open_document(&encoded).map_err(|_| BodyFormError::document())?;
        if plain_rows(&self.editor, version)? != expected || plain_rows(&reopened, saved)? != expected {
            return Err(BodyFormError::document());
        }
        let after = expected.join("\r\n");
        Ok(BodyFormFieldReview { review: FormReview { editor: self.editor, version, source: Some(self.source) }, before, after })
    }

    fn validate_values(&self, values: &BTreeMap<String, String>) -> Result<(), BodyFormError> {
        for name in values.keys() {
            if !self.fields.contains_key(name) {
                return Err(BodyFormError::new(format!("양식에 없는 항목 ‘{name}’을 삭제하세요.")));
            }
        }
        for name in self.fields.keys() {
            let value = values.get(name).ok_or_else(|| BodyFormError::new(format!("항목 ‘{name}’의 값을 입력하세요.")))?;
            if value.trim().is_empty() {
                return Err(BodyFormError::new(format!("항목 ‘{name}’의 값을 입력하세요.")));
            }
            if value.encode_utf16().count() > MAX_VALUE_UNITS || value.contains("{{") || value.contains("}}")
                || value.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}' | '\u{fffc}'))
            {
                return Err(BodyFormError::new(format!("항목 ‘{name}’에는 자리표식 없이 한 줄 180자까지 입력하세요.")));
            }
        }
        Ok(())
    }
}

fn plain_rows(editor: &Jueony, version: DocumentVersion) -> Result<Vec<String>, BodyFormError> {
    let start = editor.single_section_body_edge(version, false).ok_or_else(BodyFormError::document)?;
    let end = editor.single_section_body_edge(version, true).ok_or_else(BodyFormError::document)?;
    let text = if start.paragraph == end.paragraph {
        editor.paragraph(version, start.paragraph).map_err(|_| BodyFormError::document())?.to_owned()
    } else {
        editor.body_span_plain_text(version, start, end).map_err(|_| BodyFormError::document())?
    };
    let rows: Vec<_> = text.split("\r\n").map(str::to_owned).collect();
    if rows.len() != end.paragraph.index + 1
        || rows.iter().any(|row| row.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}' | '\u{fffc}')))
    {
        return Err(BodyFormError::document());
    }
    check_row_sizes(&rows)?;
    Ok(rows)
}

fn check_row_sizes(rows: &[String]) -> Result<(), BodyFormError> {
    if rows.iter().any(|row| row.encode_utf16().count() > MAX_PARAGRAPH_UNITS)
        || rows.iter().map(|row| row.encode_utf16().count()).sum::<usize>() + 2 * rows.len().saturating_sub(1) > MAX_TEXT_UNITS
    {
        return Err(BodyFormError::new("본문은 문단마다 4,000자, 양식 전체는 16,000자까지 처리할 수 있습니다."));
    }
    Ok(())
}

fn discover_markers(text: &str) -> Result<Vec<(&str, bool, Range<usize>)>, BodyFormError> {
    let malformed = || BodyFormError::new("본문 자리표식은 {{항목}} 또는 {{본문:항목}} 형식으로 표시하세요.");
    let mut pending = text;
    let mut discovered = Vec::new();
    while let Some(start) = pending.find("{{") {
        if pending[..start].contains("}}") { return Err(malformed()); }
        let offset = text.len() - pending.len() + start;
        let (token, rest) = pending[start + 2..].split_once("}}").ok_or_else(malformed)?;
        let narrative = token.starts_with("본문:");
        let name = token.strip_prefix("본문:").unwrap_or(token);
        let valid = name.trim() == name && name.chars().count() <= 40
            && name.chars().next().is_some_and(char::is_alphanumeric)
            && name.chars().all(|ch| ch.is_alphanumeric() || matches!(ch, ' ' | '_' | '.' | '(' | ')' | '-'));
        if !valid { return Err(malformed()); }
        discovered.push((name, narrative, offset..offset + token.len() + 4));
        pending = rest;
    }
    if pending.contains("}}") { return Err(malformed()); }
    Ok(discovered)
}
