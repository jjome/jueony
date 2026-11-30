use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

use super::BusinessTemplate;
use crate::DocumentFormat;

/// Where a reviewed value came from, relative to the template's saved agency facts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TemplateFieldSource {
    /// The saved agency fact was used unchanged.
    SavedDefault,
    /// A saved agency fact exists, but this document uses another value.
    ChangedDefault,
    /// Typed, pasted or suggested for this document only.
    Entered,
}

impl TemplateFieldSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::SavedDefault => "기본값",
            Self::ChangedDefault => "기본값 수정",
            Self::Entered => "직접 입력",
        }
    }
}

/// One line of the review table.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TemplateReviewRow {
    pub name: String,
    pub narrative: bool,
    pub source: TemplateFieldSource,
    pub value: String,
}

/// Everything shown before a filled agency form may be saved: what will be written, where each
/// value came from, and the checks the copy has to pass.
pub struct TemplateReviewSheet {
    rows: Vec<TemplateReviewRow>,
    summary: String,
    filled: String,
    blocking: Vec<String>,
    notes: Vec<String>,
    fingerprint: [u8; 32],
}

impl TemplateReviewSheet {
    /// `before` and `after` are the form's own review text for the same values.
    pub fn build(
        template: &BusinessTemplate, format: DocumentFormat, values: &BTreeMap<String, String>,
        before: &str, after: &str,
    ) -> Self {
        let defaults = template.defaults();
        let mut blocking = Vec::new();
        let mut notes = Vec::new();
        let rows: Vec<_> = template.fields().iter().map(|field| {
            let value = values.get(field.name()).cloned().unwrap_or_default();
            let source = match defaults.get(field.name()) {
                Some(saved) if *saved == value => TemplateFieldSource::SavedDefault,
                Some(_) => TemplateFieldSource::ChangedDefault,
                None => TemplateFieldSource::Entered,
            };
            if value.trim().is_empty() {
                blocking.push(format!("항목 ‘{}’의 값이 비어 있습니다.", field.name()));
            }
            TemplateReviewRow { name: field.name().to_owned(), narrative: field.narrative(), source, value }
        }).collect();
        for name in values.keys().filter(|name| !template.fields().iter().any(|field| field.name() == name.as_str())) {
            blocking.push(format!("양식에 없는 항목 ‘{name}’이 입력되었습니다."));
        }
        if after.contains("{{") || after.contains("}}") {
            blocking.push("채운 본문에 자리표식이 남아 있습니다.".to_owned());
        }
        if before == after {
            blocking.push("입력한 값이 양식에 반영되지 않았습니다.".to_owned());
        }
        let changed: Vec<_> = rows.iter().filter(|row| row.source == TemplateFieldSource::ChangedDefault)
            .map(|row| row.name.as_str()).collect();
        if !changed.is_empty() {
            notes.push(format!("저장된 기본값과 다른 항목: {}", changed.join(", ")));
        }
        let unsaved = rows.iter().filter(|row| !row.narrative && row.source == TemplateFieldSource::Entered).count();
        if unsaved != 0 {
            notes.push(format!("기본값이 없는 일반 항목 {unsaved}개는 이 사본에만 사용합니다."));
        }

        let extension = match format {
            DocumentFormat::Hwp => "HWP",
            DocumentFormat::Hwpx => "HWPX",
        };
        let fingerprint = fill_fingerprint(extension, after);
        let mut summary = format!(
            "업무 템플릿: {}\r\n기관: {}\r\n문서 종류: {}\r\n원본 파일: {}\r\n저장 형식: {extension} (원본과 같은 형식의 새 파일)\r\n결과 지문: {}\r\n\r\n",
            single_line(template.name()),
            if template.agency().is_empty() { "지정 안 함".to_owned() } else { single_line(template.agency()) },
            template.kind().label(),
            single_line(&template.form_path().to_string_lossy()),
            fingerprint_label(&fingerprint),
        );
        summary.push_str("입력 항목 (항목 · 종류 · 출처 · 값)\r\n");
        for row in &rows {
            summary.push_str(&format!(
                "· {} · {} · {} · {}\r\n",
                row.name, if row.narrative { "서술형" } else { "일반" }, row.source.label(), single_line(&row.value),
            ));
        }
        summary.push_str("\r\n양식 검사\r\n");
        if blocking.is_empty() {
            summary.push_str(&format!("· 통과: 항목 {}개 입력, 남은 자리표식 없음\r\n", rows.len()));
        }
        for finding in &blocking {
            summary.push_str(&format!("· 확인 필요: {finding}\r\n"));
        }
        for note in &notes {
            summary.push_str(&format!("· 참고: {note}\r\n"));
        }
        summary.push_str("\r\n입력 전 양식\r\n");
        summary.push_str(before);
        Self { rows, summary, filled: after.to_owned(), blocking, notes, fingerprint }
    }

    pub fn rows(&self) -> &[TemplateReviewRow] {
        &self.rows
    }

    /// Left review pane: template identity, the value table, check results and the untouched form text.
    pub fn summary(&self) -> &str {
        &self.summary
    }

    /// Right review pane: the text that the saved copy will contain.
    pub fn filled(&self) -> &str {
        &self.filled
    }

    /// Findings that must be fixed before a copy is offered for approval.
    pub fn blocking(&self) -> &[String] {
        &self.blocking
    }

    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// SHA-256 of the output format and filled text. The same template and values reproduce it.
    pub fn fingerprint(&self) -> [u8; 32] {
        self.fingerprint
    }

    pub fn fingerprint_label(&self) -> String {
        fingerprint_label(&self.fingerprint)
    }
}

fn fill_fingerprint(format: &str, filled: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(format.as_bytes());
    hasher.update([0]);
    hasher.update(filled.as_bytes());
    hasher.finalize().into()
}

fn fingerprint_label(fingerprint: &[u8; 32]) -> String {
    fingerprint[..8].iter().map(|byte| format!("{byte:02x}")).collect()
}

fn single_line(text: &str) -> String {
    text.chars().map(|ch| {
        if ch.is_control() || matches!(ch, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
            '\u{fffd}'
        } else {
            ch
        }
    }).collect()
}
