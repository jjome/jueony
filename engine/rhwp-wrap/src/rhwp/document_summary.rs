//! 문서 정보 › 문서 요약: the five summary strings a document keeps (제목, 주제, 지은이, 키워드,
//! 설명). HWP holds them in its `HwpSummaryInformation` stream and HWPX in `content.hpf`; the
//! engine reads and rewrites both and keeps every other property byte for byte.

use super::EngineDocument;
use crate::{AppliedEdit, BodyParagraph, EditDocumentError};
use serde_json::Value;

/// The engine's names for 제목, 주제, 지은이, 키워드 and 설명, in that order.
const KEYS: [&str; 5] = ["title", "subject", "author", "keywords", "description"];

/// The summary strings and whether they can be changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocumentSummary {
    /// 제목, 주제, 지은이, 키워드, 설명.
    pub values: [String; 5],
    /// False where the engine keeps the summary as it is (암호·배포·HWP3 문서).
    pub editable: bool,
}

/// The summary and the fingerprint a rewrite must name, from the engine's report.
fn parse(report: &str) -> Option<(DocumentSummary, Option<String>)> {
    let state: Value = serde_json::from_str(report).ok()?;
    let values = state.get("values")?;
    let mut summary = DocumentSummary { editable: state.get("editable").and_then(Value::as_bool) == Some(true), ..Default::default() };
    for (slot, key) in summary.values.iter_mut().zip(KEYS) {
        *slot = values.get(key)?.as_str()?.to_owned();
    }
    let fingerprint = state.get("fingerprint").and_then(Value::as_str).map(str::to_owned);
    Some((summary, fingerprint))
}

impl EngineDocument {
    /// The document's summary strings; `None` when its summary storage cannot be read.
    pub(crate) fn document_summary(&self) -> Option<DocumentSummary> {
        parse(&self.core.get_document_metadata_native()).map(|(summary, _)| summary)
    }

    /// Replaces the five summary strings as one undo step. A read-only summary, or a value with
    /// control characters other than tab and line breaks or over 4096 UTF-16 units, is refused.
    pub(crate) fn set_document_summary(&mut self, values: &[String; 5]) -> Result<AppliedEdit, EditDocumentError> {
        let first = BodyParagraph { section: 0, paragraph: 0 };
        let (current, fingerprint) = parse(&self.core.get_document_metadata_native())
            .ok_or(EditDocumentError::UnsupportedContent)?;
        if !current.editable {
            return Err(EditDocumentError::UnsupportedContent);
        }
        if &current.values == values {
            return Ok(AppliedEdit { changed: false, affected_from: first, insertion_end: None });
        }
        let fingerprint = fingerprint.ok_or(EditDocumentError::UnsupportedContent)?;
        let fields: serde_json::Map<String, Value> = KEYS.iter()
            .zip(values)
            .map(|(key, value)| ((*key).to_owned(), Value::String(value.clone())))
            .collect();
        let request = Value::Object(fields).to_string();
        self.atomic_edit(|core| {
            core.set_document_metadata_native(&fingerprint, &request).map(|_| ()).map_err(|_| EditDocumentError::InvalidRange)
        })?;
        // Hangul 2024's 문서 요약 fields show the new strings at once (12-15), in the same step.
        self.refresh_summary_fields(values);
        Ok(AppliedEdit { changed: true, affected_from: first, insertion_end: None })
    }
}

#[cfg(test)]
mod tests {
    use crate::{new_document, open_document, BodyParagraph, DocumentEdit, DocumentFormat, NewDocument, TextRange};

    fn values(title: &str) -> [String; 5] {
        [title.to_owned(), "주제 & <요약>".to_owned(), "지은이".to_owned(), "키워드1, 키워드2".to_owned(), "첫 줄\r\n둘째 줄".to_owned()]
    }

    #[test]
    fn the_summary_is_kept_in_hwpx_and_hwp_and_undone() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let paragraph = BodyParagraph { section: 0, paragraph: 0 };
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph, bytes: 0..0 }, replacement: "본문" }).unwrap();
        // A saved file is what 문서 정보 opens; its summary (the engine may fill some fields) can be written.
        let mut opened = open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        let first = opened.document_summary().unwrap();
        assert!(first.editable, "{first:?}");
        assert_ne!(first.values, values("보고서 제목"));
        assert!(opened.set_document_summary(&values("보고서 제목")).unwrap().changed);
        assert!(!opened.set_document_summary(&values("보고서 제목")).unwrap().changed, "same values");
        assert!(opened.set_document_summary(&values("bad\u{1}title")).is_err());
        let hwpx = open_document(&opened.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        assert_eq!(hwpx.document_summary().unwrap().values, values("보고서 제목"));
        assert_eq!(hwpx.paragraph_text(paragraph).unwrap(), "본문");
        let hwp = open_document(&opened.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        assert_eq!(hwp.document_summary().unwrap().values[0], "보고서 제목");
        // Undo takes the summary back.
        let mut undone = open_document(&opened.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        let checkpoint = undone.checkpoint().unwrap();
        undone.set_document_summary(&values("바뀐 제목")).unwrap();
        assert_eq!(undone.document_summary().unwrap().values[0], "바뀐 제목");
        undone.restore_checkpoint(&checkpoint).unwrap();
        assert_eq!(undone.document_summary().unwrap().values[0], "보고서 제목");
    }

    #[test]
    fn the_engine_report_is_read_key_by_key() {
        let report = r#"{"values":{"title":"제목","subject":"","author":"가","keywords":"","description":"설명"},"editable":false,"fingerprint":"f"}"#;
        let (summary, fingerprint) = super::parse(report).unwrap();
        assert_eq!(summary.values, ["제목".to_owned(), String::new(), "가".to_owned(), String::new(), "설명".to_owned()]);
        assert!(!summary.editable);
        assert_eq!(fingerprint.as_deref(), Some("f"));
        assert!(super::parse(r#"{"editable":false,"reason":"x"}"#).is_none());
    }
}
