use std::{collections::BTreeMap, fmt, ops::Range, sync::Arc};

use super::{BusinessFormTemplate, FormReview};
use crate::{
    CellTextRange, DocumentFormat, DocumentSourceLocation, DocumentVersion, HeaderFooterAddress, HeaderFooterKind,
    HeaderFooterPages, Jueony, Paragraph, ReplaceCellText, ReplaceHeaderFooterText, ReplaceText, TextRange,
    adapters::{app_source_location, footer_address},
};
use crate::file_storage::FileBinding;

const MAX_FIELDS: usize = 30;
const MAX_VALUE_UNITS: usize = 180;
const MAX_PARAGRAPH_UNITS: usize = 4_000;
const MAX_TEXT_UNITS: usize = 16_000;

#[derive(Debug)]
pub struct BodyFormError(String);

impl BodyFormError {
    fn new(message: impl Into<String>) -> Self { Self(message.into()) }

    fn document() -> Self { Self::new("한 구역의 일반 본문, 직접 평면 표 또는 직접 머리말·꼬리말 양식을 확인하세요.") }
}

impl fmt::Display for BodyFormError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result { output.write_str(&self.0) }
}

impl std::error::Error for BodyFormError {}

pub struct BodyFormFields {
    source: Arc<FileBinding>,
    editor: Jueony,
    version: DocumentVersion,
    rows: Vec<FormParagraph>,
    scope: FormScope,
    fields: BTreeMap<String, bool>,
    markers: Vec<Marker>,
}

enum FormScope {
    Plain,
    Table(rhwp_wrap::FlatTableForm),
    Stories(rhwp_wrap::DirectStoryForm),
}

struct Marker {
    field: String,
    row: usize,
    bytes: Range<usize>,
}

#[derive(PartialEq, Eq)]
struct FormParagraph {
    location: FormLocation,
    text: String,
    character_shapes: Option<Vec<u32>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FormLocation {
    Document(DocumentSourceLocation),
    StoryAnchor(Paragraph),
    Story { address: HeaderFooterAddress, paragraph: usize, page: Option<u32> },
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
        let (rows, scope) = match plain_rows(&editor, version) {
            Ok(rows) => (rows.into_iter().enumerate().map(|(index, text)| FormParagraph {
                location: FormLocation::Document(DocumentSourceLocation::Body(Paragraph { section: 0, index })),
                text, character_shapes: None,
            }).collect(), FormScope::Plain),
            Err(_) => match editor.flat_table_form(version) {
                Ok(table) => (table_rows(&table), FormScope::Table(table)),
                Err(_) => {
                    let stories = editor.direct_story_form(version).map_err(|_| BodyFormError::document())?;
                    (story_rows(&stories.paragraphs).collect(), FormScope::Stories(stories))
                }
            }
        };
        check_row_sizes(rows.iter().map(|row| row.text.as_str()))?;
        let mut fields = BTreeMap::new();
        let mut markers = Vec::new();
        for (row, paragraph) in rows.iter().enumerate() {
            let text = &paragraph.text;
            for (field, narrative, bytes) in discover_markers(text)? {
                if matches!(paragraph.location, FormLocation::StoryAnchor(_) | FormLocation::Story { page: None, .. }) {
                    return Err(BodyFormError::new(format!("항목 ‘{field}’에 화면에 표시되는 편집 대상을 지정하세요.")));
                }
                if fields.insert(field.to_owned(), narrative).is_some_and(|prior| prior != narrative) {
                    return Err(BodyFormError::new(format!("같은 항목 ‘{field}’에는 같은 표기법을 쓰세요.")));
                }
                // Native replacements inherit the preceding run, or the first surviving
                // run at paragraph start. Check that run along with the exact marker.
                let shape_range = if matches!(paragraph.location, FormLocation::Story { .. }) {
                    bytes.clone()
                } else {
                    let start = text[..bytes.start].char_indices().next_back().map_or(bytes.start, |(start, _)| start);
                    let end = if bytes.start == 0 {
                        text[bytes.end..].chars().next().map_or(bytes.end, |next| bytes.end + next.len_utf8())
                    } else {
                        bytes.end
                    };
                    start..end
                };
                if !single_character_shape(&editor, version, paragraph, shape_range)? {
                    return Err(BodyFormError::new(format!("항목 ‘{field}’과 입력 위치의 글자 모양을 일치시키세요.")));
                }
                markers.push(Marker { field: field.into(), row, bytes });
            }
        }
        if fields.is_empty() { return Err(BodyFormError::new("양식에서 {{항목}} 또는 {{본문:항목}}을 찾지 못했습니다.")); }
        if fields.len() > MAX_FIELDS { return Err(BodyFormError::new("양식에 서로 다른 입력 항목을 30개까지 사용할 수 있습니다.")); }
        Ok(BodyFormFields { source: self.source, editor, version, rows, scope, fields, markers })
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
        let before = review_text(&self.rows);
        let mut expected = self.rows;
        let mut body_edits = Vec::new();
        let mut cell_edits = Vec::new();
        let mut story_edits = Vec::new();
        for marker in self.markers.iter().rev() {
            let replacement = values[&marker.field].as_str();
            let row = &mut expected[marker.row];
            if let Some(shapes) = &mut row.character_shapes {
                let first = row.text[..marker.bytes.start].chars().count();
                let last = first + row.text[marker.bytes.clone()].chars().count();
                let shape = shapes[first];
                shapes.splice(first..last, std::iter::repeat_n(shape, replacement.chars().count()));
            }
            row.text.replace_range(marker.bytes.clone(), replacement);
            match row.location {
                FormLocation::Document(DocumentSourceLocation::Body(paragraph)) => body_edits.push(ReplaceText { version: self.version,
                    range: TextRange { paragraph, bytes: marker.bytes.clone() }, replacement,
                }),
                FormLocation::Document(DocumentSourceLocation::Cell(paragraph)) => {
                    cell_edits.push((CellTextRange { paragraph, bytes: marker.bytes.clone() }, replacement));
                }
                FormLocation::Story { address, paragraph, page: Some(page) } => {
                    story_edits.push((page, address, paragraph, marker.bytes.clone(), replacement));
                }
                _ => return Err(BodyFormError::document()),
            }
        }
        check_row_sizes(expected.iter().map(|row| row.text.as_str()))?;
        let mut version = self.editor.replace_text_batch(self.version, body_edits).map_err(|_| BodyFormError::document())?;
        for (range, replacement) in cell_edits {
            version = self.editor.replace_cell_text(ReplaceCellText { version, range, replacement })
                .map_err(|_| BodyFormError::document())?.version;
        }
        for (page, address, paragraph, bytes, replacement) in story_edits {
            version = self.editor.replace_header_footer_form_text(page, paragraph, ReplaceHeaderFooterText {
                version, address, bytes, replacement,
            }).map_err(|_| BodyFormError::document())?;
        }
        let encoded = self.editor.encode_document(version, self.source.format()).map_err(|_| BodyFormError::document())?;
        let mut reopened = crate::open();
        let saved = reopened.open_document(&encoded).map_err(|_| BodyFormError::document())?;
        match self.scope {
            FormScope::Table(original) => {
                let staged = self.editor.flat_table_form(version).map_err(|_| BodyFormError::document())?;
                let persisted = reopened.flat_table_form(saved).map_err(|_| BodyFormError::document())?;
                if !original.preserves_structure(&staged) || !staged.same_grid(&persisted)
                    || table_rows(&staged) != expected || table_rows(&persisted) != expected
                {
                    return Err(BodyFormError::document());
                }
            }
            FormScope::Stories(original) => {
                let staged = self.editor.direct_story_form(version).map_err(|_| BodyFormError::document())?;
                let persisted = reopened.direct_story_form(saved).map_err(|_| BodyFormError::document())?;
                if !original.preserves_structure(&staged) || !staged.same_story_owners(&persisted)
                    || story_rows(&staged.paragraphs).collect::<Vec<_>>() != expected
                    || story_rows(&persisted.paragraphs).collect::<Vec<_>>() != expected
                {
                    return Err(BodyFormError::document());
                }
            }
            FormScope::Plain => {
                let expected_text = || expected.iter().map(|row| row.text.as_str());
                if plain_rows(&self.editor, version)?.iter().map(String::as_str).ne(expected_text())
                    || plain_rows(&reopened, saved)?.iter().map(String::as_str).ne(expected_text())
                {
                    return Err(BodyFormError::document());
                }
            }
        }
        let after = review_text(&expected);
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
    Ok(rows)
}

fn check_row_sizes<'a>(rows: impl Iterator<Item = &'a str>) -> Result<(), BodyFormError> {
    let mut total = 0;
    for (index, row) in rows.enumerate() {
        let units = row.encode_utf16().count();
        total += units + usize::from(index != 0) * 2;
        if units > MAX_PARAGRAPH_UNITS || total > MAX_TEXT_UNITS {
            return Err(BodyFormError::new("문단마다 4,000자, 양식 전체는 16,000자까지 처리할 수 있습니다."));
        }
    }
    Ok(())
}

fn table_rows(table: &rhwp_wrap::FlatTableForm) -> Vec<FormParagraph> {
    table.paragraphs.iter().map(|paragraph| FormParagraph {
        location: FormLocation::Document(app_source_location(paragraph.location)), text: paragraph.text.clone(),
        character_shapes: Some(paragraph.character_shapes.clone()),
    }).chain(story_rows(&table.story_paragraphs)).collect()
}

fn story_rows(paragraphs: &[rhwp_wrap::DirectStoryFormParagraph]) -> impl Iterator<Item = FormParagraph> + '_ {
    use rhwp_wrap::DirectStoryFormTarget;
    paragraphs.iter().map(|row| {
        let location = match row.target {
            DirectStoryFormTarget::Body { address, editable } => {
                let body = Paragraph { section: address.section, index: address.paragraph };
                if editable { FormLocation::Document(DocumentSourceLocation::Body(body)) } else { FormLocation::StoryAnchor(body) }
            }
            DirectStoryFormTarget::Story { address, paragraph, page } =>
                FormLocation::Story { address: footer_address(address), paragraph, page },
        };
        FormParagraph { location, text: row.text.clone(), character_shapes: Some(row.character_shapes.clone()) }
    })
}

fn single_character_shape(
    editor: &Jueony, version: DocumentVersion, row: &FormParagraph, bytes: Range<usize>,
) -> Result<bool, BodyFormError> {
    if let Some(shapes) = &row.character_shapes {
        let first = row.text[..bytes.start].chars().count();
        let last = first + row.text[bytes].chars().count();
        let range = shapes.get(first..last).ok_or_else(BodyFormError::document)?;
        return Ok(range.first().is_some_and(|shape| range.iter().all(|candidate| candidate == shape)));
    }
    let FormLocation::Document(DocumentSourceLocation::Body(paragraph)) = row.location else { return Err(BodyFormError::document()); };
    editor.body_range_has_single_character_shape(version, TextRange { paragraph, bytes }).map_err(|_| BodyFormError::document())
}

fn review_text(rows: &[FormParagraph]) -> String {
    rows.iter().map(|row| match row.location {
        FormLocation::Document(DocumentSourceLocation::Cell(cell)) =>
            format!("표 {}행 {}열 · {}", cell.row + 1, cell.column + 1, row.text),
        FormLocation::Story { address, paragraph, .. } => {
            let kind = match address.kind { HeaderFooterKind::Header => "머리말", HeaderFooterKind::Footer => "꼬리말" };
            let pages = match address.pages { HeaderFooterPages::All => "모든 쪽",
                HeaderFooterPages::Odd => "홀수 쪽", HeaderFooterPages::Even => "짝수 쪽" };
            format!("{pages} {kind} {}문단 · {}", paragraph + 1, row.text)
        }
        _ => row.text.clone(),
    }).collect::<Vec<_>>().join("\r\n")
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
