//! 문서 정보 › 문서 요약: the six summary strings a document keeps (제목, 주제, 지은이, 키워드,
//! 설명, 날짜). HWP holds them in its `HwpSummaryInformation` stream (날짜 as the text property
//! 0x14) and HWPX in `content.hpf` (`<opf:meta name="date">`); the engine reads and rewrites both
//! and keeps every other property byte for byte.

use super::EngineDocument;
use crate::{AppliedEdit, BodyParagraph, EditDocumentError};
use serde_json::Value;

/// The engine's names for 제목, 주제, 지은이, 키워드, 설명 and 날짜, in that order.
const KEYS: [&str; 6] = ["title", "subject", "author", "keywords", "description", "date"];

/// Where 날짜 stands in [`DocumentSummary::values`].
pub(crate) const SUMMARY_DATE: usize = 5;

/// The summary strings and whether they can be changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocumentSummary {
    /// 제목, 주제, 지은이, 키워드, 설명, 날짜. Hangul 2024 writes 날짜 as free text, the moment a
    /// document was made: "2026년 12월 17일 목요일 오전 8:34:47".
    pub values: [String; 6],
    /// False where the engine keeps the summary as it is (암호·배포·HWP3 문서).
    pub editable: bool,
}

/// The summary and the fingerprint a rewrite must name, from the engine's report.
fn parse(report: &str) -> Option<(DocumentSummary, Option<String>)> {
    let state: Value = serde_json::from_str(report).ok()?;
    let values = state.get("values")?;
    let mut summary = DocumentSummary { editable: state.get("editable").and_then(Value::as_bool) == Some(true), ..Default::default() };
    for (index, (slot, key)) in summary.values.iter_mut().zip(KEYS).enumerate() {
        *slot = match values.get(key) {
            Some(value) => value.as_str()?.to_owned(),
            // An engine that predates 날짜 reports five strings.
            None if index == SUMMARY_DATE => String::new(),
            None => return None,
        };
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
    pub(crate) fn set_document_summary(&mut self, values: &[String; 6]) -> Result<AppliedEdit, EditDocumentError> {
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

    fn values(title: &str) -> [String; 6] {
        [
            title.to_owned(), "주제 & <요약>".to_owned(), "지은이".to_owned(), "키워드1, 키워드2".to_owned(),
            "첫 줄\r\n둘째 줄".to_owned(), "2026년 12월 17일 목요일 오전 8:34:47".to_owned(),
        ]
    }

    const FIELDS_HWP: &[u8] = include_bytes!("../../tests/fixtures/hangul-modify-fields.hwp");
    const FIELDS_HWPX: &[u8] = include_bytes!("../../tests/fixtures/hangul-modify-fields.hwpx");

    /// The summary property set's raw stream and `content.hpf` of an encoded file.
    fn stored(document: &crate::Document) -> (Option<Vec<u8>>, Option<String>) {
        let core = document.inner.core.document();
        let summary = core.extra_streams.iter().find(|entry| entry.0.ends_with("HwpSummaryInformation")).map(|entry| entry.1.clone());
        let xml = core.hwpx_aux_entries.iter().find(|entry| entry.0 == "Contents/content.hpf")
            .map(|entry| String::from_utf8(entry.1.clone()).unwrap());
        (summary, xml)
    }

    /// Whether the summary stream holds `text` as the UTF-16 string of property 0x14.
    fn holds_date(summary: &[u8], text: &str) -> bool {
        let mut wide = vec![0x1f, 0, 0, 0];
        wide.extend(((text.encode_utf16().count() + 1) as u32).to_le_bytes());
        wide.extend(text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
        summary.windows(wide.len()).any(|window| window == wide.as_slice())
    }

    #[test]
    fn the_date_is_read_and_written_where_hangul_keeps_it() {
        // Hangul 2024 saved these with 날짜 "2026년 12월 14일 월요일 오후 11:40:25" (0x14 / meta "date").
        let hangul = "2026년 12월 14일 월요일 오후 11:40:25";
        // The HWPX file keeps field parameters HWP cannot hold, so it is saved as HWPX only.
        for (bytes, formats) in [(FIELDS_HWP, &[DocumentFormat::Hwp, DocumentFormat::Hwpx][..]), (FIELDS_HWPX, &[DocumentFormat::Hwpx][..])] {
            let mut opened = open_document(bytes).unwrap();
            let summary = opened.document_summary().unwrap();
            assert_eq!(summary.values[super::SUMMARY_DATE], hangul);
            let mut changed = summary.values.clone();
            changed[super::SUMMARY_DATE] = "날짜값 1".to_owned();
            assert!(opened.set_document_summary(&changed).unwrap().changed);
            for &format in formats {
                let saved = open_document(&opened.encode(format).unwrap()).unwrap();
                assert_eq!(saved.document_summary().unwrap().values, changed, "{format:?}");
                if format == DocumentFormat::Hwpx {
                    let xml = stored(&saved).1.unwrap();
                    assert!(xml.contains("name=\"date\" content=\"text\">날짜값 1<"), "{xml}");
                } else {
                    assert!(holds_date(&stored(&saved).0.unwrap(), "날짜값 1"));
                }
            }
            // Cleared, as Hangul shows an empty 날짜 until the next save fills it.
            changed[super::SUMMARY_DATE].clear();
            assert!(opened.set_document_summary(&changed).unwrap().changed);
            let cleared = open_document(&opened.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
            assert_eq!(cleared.document_summary().unwrap().values[super::SUMMARY_DATE], "");
        }
    }

    #[test]
    fn a_new_document_takes_an_author_and_a_date() {
        let mut document = new_document(NewDocument::default()).unwrap();
        let mut summary = document.document_summary().unwrap().values;
        assert!(document.document_summary().unwrap().editable);
        // A new document stamped as Hangul stamps it: 지은이 and the moment it was made.
        summary[2] = "시험 사용자".to_owned();
        summary[super::SUMMARY_DATE] = "2026년 12월 17일 목요일 오후 12:05:09".to_owned();
        assert!(document.set_document_summary(&summary).unwrap().changed);
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let saved = open_document(&document.encode(format).unwrap()).unwrap();
            assert_eq!(saved.document_summary().unwrap().values, summary, "{format:?}");
        }
        // A file read as HWPX takes its 날짜 into HWP's summary stream too.
        let mut hwpx = open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        summary[super::SUMMARY_DATE] = "HWPX에서 고친 날짜".to_owned();
        hwpx.set_document_summary(&summary).unwrap();
        let hwp = open_document(&hwpx.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        assert_eq!(hwp.document_summary().unwrap().values, summary);
        assert!(holds_date(&stored(&hwp).0.unwrap(), "HWPX에서 고친 날짜"));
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
        let report = r#"{"values":{"title":"제목","subject":"","author":"가","keywords":"","description":"설명","date":"날"},"editable":false,"fingerprint":"f"}"#;
        let (summary, fingerprint) = super::parse(report).unwrap();
        assert_eq!(summary.values, ["제목", "", "가", "", "설명", "날"].map(str::to_owned));
        let older = r#"{"values":{"title":"제목","subject":"","author":"가","keywords":"","description":"설명"},"editable":true}"#;
        assert_eq!(super::parse(older).unwrap().0.values[super::SUMMARY_DATE], "");
        assert!(!summary.editable);
        assert_eq!(fingerprint.as_deref(), Some("f"));
        assert!(super::parse(r#"{"editable":false,"reason":"x"}"#).is_none());
    }
}
