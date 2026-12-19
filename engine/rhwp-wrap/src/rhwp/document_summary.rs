//! 문서 정보 › 문서 요약: the six summary strings a document keeps (제목, 주제, 지은이, 키워드,
//! 설명, 날짜). HWP holds them in its `HwpSummaryInformation` stream (날짜 as the text property
//! 0x14) and HWPX in `content.hpf` (`<opf:meta name="date">`); the engine reads and rewrites both
//! and keeps every other property byte for byte.

use super::EngineDocument;
use ::rhwp::model::control::Control;
use ::rhwp::model::paragraph::Paragraph;
use ::rhwp::model::shape::{Caption, ShapeObject};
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
    /// 마지막 저장한 사람: who saved the file last (HWP property 8, HWPX `lastsaveby`); Hangul
    /// 2024 writes it on each save, and so does Jueony (`stamp_save`).
    pub last_saved_by: String,
}

/// The longest 제목 Hangul 2024 takes from the body (12-17: a 302-character first paragraph
/// gave a 256-character title).
const BODY_TITLE_LIMIT: usize = 256;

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
    // An engine that predates 마지막 저장한 사람 does not report it.
    summary.last_saved_by = match values.get("lastsaveby") {
        Some(value) => value.as_str()?.to_owned(),
        None => String::new(),
    };
    let fingerprint = state.get("fingerprint").and_then(Value::as_str).map(str::to_owned);
    Some((summary, fingerprint))
}

/// The 제목 Hangul 2024 gives a document whose 제목 is empty when it saves it (12-17): the text
/// of the first body paragraph that has any, from its first non-blank character up to a tab,
/// line break or field, at most 256 characters; empty for a document without text (Hangul
/// left an empty document's 제목 empty, not its file name).
fn body_title(paragraphs: &[&Paragraph]) -> String {
    for paragraph in paragraphs {
        let field = paragraph.field_ranges.iter().map(|range| range.start_char_idx).min();
        let shown: String = paragraph.text.chars().enumerate()
            .take_while(|(index, unit)| field.is_none_or(|start| *index < start) && !unit.is_control())
            .map(|(_, unit)| unit)
            .collect();
        let title: String = shown.trim_start().chars().take(BODY_TITLE_LIMIT).collect();
        if !title.is_empty() {
            return title;
        }
    }
    String::new()
}

/// The program an HWP file's summary names as the one that saved it last (property 9, where
/// Hangul 2024 writes "13, 0, 0, 711 WIN32LEWindows_10"). The wrapper ships with Jueony at
/// Jueony's version.
pub(crate) const SAVING_PROGRAM: &str = concat!("Jueony ", env!("CARGO_PKG_VERSION"));

/// The program an HWPX package's `version.xml` names as the one that saved it last
/// (`application`, `appVersion`), where Hangul 2024 writes "Hancom Office Hangul" and
/// "13, 0, 0, 711 WIN32LEWindows_10".
pub(crate) const SAVING_APPLICATION: &str = "Jueony";
pub(crate) const SAVING_APP_VERSION: &str = env!("CARGO_PKG_VERSION");

const VERSION_PART: &str = "version.xml";

/// The `version.xml` of a document that has none (a new document, or one read from HWP): Hangul
/// 2024's own format values — the target, the format version 5.1.1.0, Windows and OWPML 1.5,
/// which decides how Hangul lays the file out (12-18: `xmlVersion` 1.2 and 1.3 moved paragraph
/// margins and lines) — with Jueony as the program.
fn fresh_version_xml() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes" ?>"#,
            r#"<hv:HCFVersion xmlns:hv="http://www.hancom.co.kr/hwpml/2011/version" tagetApplication="WORDPROCESSOR" "#,
            r#"major="5" minor="1" micro="1" buildNumber="0" os="1" xmlVersion="1.5" application="{}" appVersion="{}"/>"#,
        ),
        SAVING_APPLICATION, SAVING_APP_VERSION,
    )
}

/// `xml` with the `HCFVersion` element's `application` and `appVersion` naming `application` and
/// `version`, every other byte kept; `None` when it holds no such element.
fn version_xml_naming(xml: &str, application: &str, version: &str) -> Option<String> {
    let name = xml.find("HCFVersion").filter(|at| xml[..*at].trim_end_matches(|unit: char| unit.is_alphanumeric() || unit == ':').ends_with('<'))?;
    let end = name + xml[name..].find('>')?;
    let closing = if xml[..end].ends_with('/') { end - 1 } else { end };
    let mut tag = xml[name..closing].to_owned();
    for (attribute, value) in [("application", application), ("appVersion", version)] {
        let value = escape_attribute(value);
        let found = tag.match_indices(&format!("{attribute}=")).map(|(at, _)| at)
            .find(|at| tag[..*at].ends_with(char::is_whitespace));
        match found {
            Some(at) => {
                let open = at + attribute.len() + 1;
                let quote = tag[open..].chars().next().filter(|unit| *unit == '"' || *unit == '\'')?;
                let close = open + 1 + tag[open + 1..].find(quote)?;
                tag.replace_range(open + 1..close, &value);
            }
            None => tag.push_str(&format!(" {attribute}=\"{value}\"")),
        }
    }
    Some(format!("{}{}{}", &xml[..name], tag, &xml[closing..]))
}

fn escape_attribute(value: &str) -> String {
    value.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;")
}

/// The paragraph count Hangul 2024 stores on saving (summary property 0x15, 12-17): every
/// paragraph of every paragraph list — body, table cells, captions, headers and footers, notes
/// (body "본문" with a 2x2 table of five cell paragraphs and "표 뒤" gave 7, a footnote 2, a
/// header 2, a captioned 1x1 table 4, three paragraphs with an empty one 3, two empty ones 2) —
/// except that a document of one empty paragraph counts 0.
pub(crate) fn stored_paragraph_count(document: &::rhwp::model::document::Document) -> u32 {
    let mut count = 0;
    for section in &document.sections {
        for page in &section.section_def.master_pages {
            count += paragraphs_in(&page.paragraphs);
        }
        count += paragraphs_in(&section.paragraphs);
    }
    let empty = || {
        document.sections.first().and_then(|section| section.paragraphs.first()).is_some_and(|only| {
            only.text.is_empty() && only.controls.iter().all(|control| matches!(control, Control::SectionDef(_) | Control::ColumnDef(_)))
        })
    };
    if count == 1 && empty() { 0 } else { count }
}

fn paragraphs_in(paragraphs: &[Paragraph]) -> u32 {
    paragraphs.iter().map(|paragraph| 1 + paragraph.controls.iter().map(control_paragraphs).sum::<u32>()).sum()
}

fn caption_paragraphs(caption: Option<&Caption>) -> u32 {
    caption.map_or(0, |caption| paragraphs_in(&caption.paragraphs))
}

fn control_paragraphs(control: &Control) -> u32 {
    match control {
        Control::Table(table) => {
            table.cells.iter().map(|cell| paragraphs_in(&cell.paragraphs)).sum::<u32>() + caption_paragraphs(table.caption.as_ref())
        }
        Control::Shape(shape) => shape_paragraphs(shape),
        Control::Picture(picture) => caption_paragraphs(picture.caption.as_ref()),
        Control::Header(header) => paragraphs_in(&header.paragraphs),
        Control::Footer(footer) => paragraphs_in(&footer.paragraphs),
        Control::Footnote(note) => paragraphs_in(&note.paragraphs),
        Control::Endnote(note) => paragraphs_in(&note.paragraphs),
        Control::HiddenComment(comment) => paragraphs_in(&comment.paragraphs),
        // Master pages are counted once, from the section's definition.
        _ => 0,
    }
}

fn shape_paragraphs(shape: &ShapeObject) -> u32 {
    let own = match shape {
        ShapeObject::Group(group) => {
            return group.children.iter().map(shape_paragraphs).sum::<u32>() + caption_paragraphs(group.caption.as_ref());
        }
        ShapeObject::Picture(picture) => return caption_paragraphs(picture.caption.as_ref()),
        ShapeObject::Chart(chart) => caption_paragraphs(chart.caption.as_ref()),
        ShapeObject::Ole(ole) => caption_paragraphs(ole.caption.as_ref()),
        _ => 0,
    };
    own + shape.drawing().map_or(0, |drawing| {
        drawing.text_box.as_ref().map_or(0, |text_box| paragraphs_in(&text_box.paragraphs)) + caption_paragraphs(drawing.caption.as_ref())
    })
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

    /// The 제목 an empty 제목 takes when the document is saved, as Hangul 2024 fills it.
    pub(crate) fn summary_title_from_body(&self) -> String {
        let paragraphs: Vec<&Paragraph> = self.core.document().sections.iter()
            .flat_map(|section| section.paragraphs.iter())
            .collect();
        body_title(&paragraphs)
    }

    /// What Hangul 2024 writes into the summary each time it saves (12-17): 마지막 저장한 사람
    /// `user` (left as it is when empty), the save's moment `now` (FILETIME ticks, UTC) as the
    /// modified time, and `now` as the created time of a file that has none. Not an undo step:
    /// the caller stamps the document just before it is encoded. True when something changed.
    pub(crate) fn stamp_save(&mut self, user: &str, now: u64) -> Result<bool, EditDocumentError> {
        let (current, fingerprint) = parse(&self.core.get_document_metadata_native())
            .ok_or(EditDocumentError::UnsupportedContent)?;
        let program_changed = self.stamp_saving_program();
        self.carry_custom_properties();
        if !current.editable {
            return Ok(program_changed);
        }
        let mut changed = program_changed;
        let user = user.trim();
        if !user.is_empty() && current.last_saved_by != user {
            let fingerprint = fingerprint.ok_or(EditDocumentError::UnsupportedContent)?;
            let mut fields: serde_json::Map<String, Value> = KEYS.iter()
                .zip(&current.values)
                .map(|(key, value)| ((*key).to_owned(), Value::String(value.clone())))
                .collect();
            fields.insert("lastsaveby".to_owned(), Value::String(user.to_owned()));
            let request = Value::Object(fields).to_string();
            self.atomic_edit(|core| {
                core.set_document_metadata_native(&fingerprint, &request).map(|_| ()).map_err(|_| EditDocumentError::InvalidRange)
            })?;
            changed = true;
        }
        let created_absent = self.stored_times().is_some_and(|times| times["created"]["state"] == "absent");
        let mut times = vec![("modified", now)];
        if created_absent {
            times.push(("created", now));
        }
        let times_changed = self.set_stored_times(&times)?;
        // After the times, so a file read as HWPX has its summary's times before other properties.
        let statistics_changed = self.stamp_save_statistics()?;
        Ok(times_changed || statistics_changed || changed)
    }

    /// The saving program, page count and paragraph count Hangul 2024 writes into an HWP file's
    /// summary on each save (12-17; property 9 "13, 0, 0, 711 WIN32LEWindows_10", 14 and 0x15).
    /// Jueony names itself (`SAVING_PROGRAM`), not Hangul. Hangul wrote the counts of the
    /// document as it was at its previous save (0 and 0 at a new document's first save); Jueony
    /// writes those of the document it saves.
    fn stamp_save_statistics(&mut self) -> Result<bool, EditDocumentError> {
        let pages = self.core.page_count();
        let paragraphs = stored_paragraph_count(self.core.document());
        self.atomic_edit(|core| {
            core.set_document_save_statistics_native(SAVING_PROGRAM, pages, paragraphs).map_err(|_| EditDocumentError::InvalidRange)
        })
    }

    /// Names Jueony in the HWPX `version.xml` the next HWPX save writes, as Hangul 2024 names
    /// itself there on each save (12-18: a file another program named was saved back with
    /// "Hancom Office Hangul" and Hangul's version). A document without one (new, or read from
    /// HWP) takes Hangul 2024's format values with Jueony as the program, not the engine
    /// template's "Hancom Office Hangul" `11, 0, 0, 3524`; a file read as HWPX keeps every other
    /// attribute, `xmlVersion` above all, which decides its layout. True when it changed.
    fn stamp_saving_program(&mut self) -> bool {
        let current = self.core.document().hwpx_aux_entry(VERSION_PART);
        let next = match current {
            None => fresh_version_xml(),
            Some(bytes) => {
                let named = std::str::from_utf8(bytes).ok()
                    .and_then(|xml| version_xml_naming(xml, SAVING_APPLICATION, SAVING_APP_VERSION));
                match named {
                    Some(named) => named,
                    None => return false,
                }
            }
        };
        if current == Some(next.as_bytes()) {
            return false;
        }
        let entries = &mut self.core.document_mut().hwpx_aux_entries;
        match entries.iter_mut().find(|entry| entry.0 == VERSION_PART) {
            Some(entry) => entry.1 = next.into_bytes(),
            None => entries.push((VERSION_PART.to_owned(), next.into_bytes())),
        }
        true
    }

    /// The created time of a document just made: Hangul 2024 gave a new document the moment it
    /// was made (12-17), where Jueony's blank document carries its template's. Not an undo step.
    pub(crate) fn stamp_created(&mut self, now: u64) -> Result<bool, EditDocumentError> {
        self.set_stored_times(&[("created", now)])
    }

    /// The engine's report of the stored created, modified and printed times.
    fn stored_times(&self) -> Option<Value> {
        let state: Value = serde_json::from_str(&self.core.get_document_stored_information_edit_state_native()).ok()?;
        (state["editable"] == true).then(|| state["information"].clone())
    }

    /// Sets stored times (`created`, `modified`) to FILETIME ticks, in HWP's summary stream and
    /// HWPX's `CreatedDate`/`ModifiedDate` alike; nothing where the engine keeps them as they are.
    fn set_stored_times(&mut self, times: &[(&str, u64)]) -> Result<bool, EditDocumentError> {
        let state: Value = serde_json::from_str(&self.core.get_document_stored_information_edit_state_native())
            .map_err(|_| EditDocumentError::UnsupportedContent)?;
        if state["editable"] != true {
            return Ok(false);
        }
        let fingerprint = state["fingerprint"].as_str().ok_or(EditDocumentError::UnsupportedContent)?.to_owned();
        let values: serde_json::Map<String, Value> = times.iter()
            .map(|(key, ticks)| ((*key).to_owned(), Value::String(ticks.to_string())))
            .collect();
        let request = serde_json::json!({ "schemaVersion": 1, "values": values }).to_string();
        let report = self.atomic_edit(|core| {
            core.set_document_stored_information_native(&fingerprint, &request).map_err(|_| EditDocumentError::InvalidRange)
        })?;
        Ok(serde_json::from_str::<Value>(&report).ok().is_some_and(|report| report["changed"] == true))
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

    /// FILETIME ticks of a UTC moment, whole seconds.
    fn ticks(text: &str) -> u64 {
        // Hangul saved these moments (12-17): 2026-12-17T07:43:14Z, made; 07:43:24Z, saved.
        let seconds = match text {
            "2026-12-17T07:43:14Z" => 13_441_966_994,
            "2026-12-17T07:43:24Z" => 13_441_967_004,
            "2026-12-17T07:50:00Z" => 13_441_967_400,
            _ => unreachable!(),
        };
        seconds * 10_000_000
    }

    /// Whether the summary stream holds `text` as the UTF-16 string of property `pid`.
    fn holds_string(summary: &[u8], pid: u32, text: &str) -> bool {
        let mut wide = vec![0x1f, 0, 0, 0];
        wide.extend(((text.encode_utf16().count() + 1) as u32).to_le_bytes());
        wide.extend(text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
        let Some(at) = summary.windows(wide.len()).position(|window| window == wide.as_slice()) else { return false };
        // The property table entry that points at the string names `pid`.
        let offset = u32::from_le_bytes(summary[44..48].try_into().unwrap()) as usize;
        let count = u32::from_le_bytes(summary[offset + 4..offset + 8].try_into().unwrap()) as usize;
        (0..count).any(|entry| {
            let base = offset + 8 + entry * 8;
            let id = u32::from_le_bytes(summary[base..base + 4].try_into().unwrap());
            let place = u32::from_le_bytes(summary[base + 4..base + 8].try_into().unwrap()) as usize;
            id == pid && offset + place == at
        })
    }

    #[test]
    fn saving_stamps_who_saved_and_when_as_hangul_does() {
        // Hangul 2024 (12-17) wrote 마지막 저장한 사람 (HWP property 8, HWPX `lastsaveby`), the
        // made moment as CreatedDate and each save's moment as ModifiedDate.
        let user = "시험 사용자";
        let mut document = new_document(NewDocument::default()).unwrap();
        assert!(document.stamp_created(ticks("2026-12-17T07:43:14Z")).unwrap());
        assert!(document.stamp_save(user, ticks("2026-12-17T07:43:24Z")).unwrap());
        assert_eq!(document.document_summary().unwrap().last_saved_by, user);
        assert!(!document.stamp_save(user, ticks("2026-12-17T07:43:24Z")).unwrap(), "the same stamp changes nothing");
        let hwpx = open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        let xml = stored(&hwpx).1.unwrap();
        assert!(xml.contains("<opf:meta name=\"lastsaveby\" content=\"text\">시험 사용자</opf:meta>"), "{xml}");
        assert!(xml.contains(">2026-12-17T07:43:14Z<") && xml.contains(">2026-12-17T07:43:24Z<"), "{xml}");
        assert_eq!(hwpx.document_summary().unwrap().last_saved_by, user);
        let hwp = open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        assert!(holds_string(&stored(&hwp).0.unwrap(), 8, user));
        assert_eq!(hwp.document_summary().unwrap().last_saved_by, user);
        // The next save keeps the created time and moves the modified one; another user takes over.
        let mut again = hwpx;
        assert!(again.stamp_save("다른 사용자", ticks("2026-12-17T07:50:00Z")).unwrap());
        let xml = stored(&open_document(&again.encode(DocumentFormat::Hwpx).unwrap()).unwrap()).1.unwrap();
        assert!(xml.contains(">2026-12-17T07:43:14Z<") && xml.contains(">2026-12-17T07:50:00Z<"), "{xml}");
        assert!(xml.contains(">다른 사용자<") && !xml.contains(user), "{xml}");
        // 문서 정보 changes leave 마지막 저장한 사람 alone; an empty user leaves it too.
        let mut summary = again.document_summary().unwrap().values;
        summary[0] = "제목".to_owned();
        again.set_document_summary(&summary).unwrap();
        again.stamp_save("", ticks("2026-12-17T07:50:00Z")).unwrap();
        assert_eq!(again.document_summary().unwrap().last_saved_by, "다른 사용자");
    }

    /// The raw value of property `pid` in a summary stream, up to the next property's place.
    fn property(summary: &[u8], pid: u32) -> Option<Vec<u8>> {
        let at = |place: usize| u32::from_le_bytes(summary[place..place + 4].try_into().unwrap()) as usize;
        let offset = at(44);
        let (size, count) = (at(offset), at(offset + 4));
        let places: Vec<(u32, usize)> = (0..count).map(|entry| (at(offset + 8 + entry * 8) as u32, at(offset + 12 + entry * 8))).collect();
        let place = places.iter().find(|entry| entry.0 == pid)?.1;
        let end = places.iter().map(|entry| entry.1).filter(|other| *other > place).min().unwrap_or(size);
        Some(summary[offset + place..offset + end].to_vec())
    }

    /// The VT_I4 value of property `pid`.
    fn integer(summary: &[u8], pid: u32) -> Option<u32> {
        let raw = property(summary, pid)?;
        assert_eq!(raw[..4], [3, 0, 0, 0], "property {pid} is a VT_I4");
        Some(u32::from_le_bytes(raw[4..8].try_into().unwrap()))
    }

    #[test]
    fn saving_writes_the_program_and_counts_as_hangul_s_summary_does() {
        // Hangul 2024 (12-17) wrote property 9 "13, 0, 0, 711 WIN32LEWindows_10", 14 the pages
        // and 0x15 the paragraphs; Jueony names itself and counts the document it saves.
        let paragraph = |index| BodyParagraph { section: 0, paragraph: index };
        let mut document = new_document(NewDocument::default()).unwrap();
        document.apply(DocumentEdit::ReplaceText { range: TextRange { paragraph: paragraph(0), bytes: 0..0 }, replacement: "가나다" }).unwrap();
        document.apply(DocumentEdit::SplitParagraph { at: crate::TextPosition { paragraph: paragraph(0), byte: "가나다".len() } }).unwrap();
        document.apply(DocumentEdit::SplitParagraph { at: crate::TextPosition { paragraph: paragraph(1), byte: 0 } }).unwrap();
        assert_eq!(super::stored_paragraph_count(document.inner.core.document()), 3);
        assert!(document.stamp_save("시험 사용자", ticks("2026-12-17T07:43:24Z")).unwrap());
        assert!(!document.stamp_save("시험 사용자", ticks("2026-12-17T07:43:24Z")).unwrap(), "the same stamp changes nothing");
        // Kept through HWP, and through HWPX (which keeps none of them in content.hpf) to HWP.
        let hwp = open_document(&document.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        let hwpx = open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        let xml = stored(&hwpx).1.unwrap();
        assert!(!xml.contains("Jueony"), "{xml}");
        let through = open_document(&hwpx.encode(DocumentFormat::Hwp).unwrap()).unwrap();
        for saved in [&hwp, &through] {
            let summary = stored(saved).0.unwrap();
            assert!(holds_string(&summary, 9, super::SAVING_PROGRAM));
            assert!(super::SAVING_PROGRAM.starts_with("Jueony "));
            assert_eq!(integer(&summary, 14), Some(1));
            assert_eq!(integer(&summary, 21), Some(3));
        }
        // A table's cell paragraphs count too (Hangul: 2x2 table, "표 뒤" → 7).
        let mut table = hwp;
        let before = super::stored_paragraph_count(table.inner.core.document());
        table.apply(DocumentEdit::InsertTable { at: crate::TextPosition { paragraph: paragraph(2), byte: 0 }, rows: 2, columns: 2 }).unwrap();
        let body = table.inner.core.document().sections[0].paragraphs.len() as u32;
        assert_eq!(super::stored_paragraph_count(table.inner.core.document()), body + 4);
        assert!(body + 4 > before);
        assert!(table.stamp_save("시험 사용자", ticks("2026-12-17T07:50:00Z")).unwrap());
        let summary = stored(&open_document(&table.encode(DocumentFormat::Hwp).unwrap()).unwrap()).0.unwrap();
        assert_eq!(integer(&summary, 21), Some(body + 4));
        // A document of one empty paragraph counts 0 (Hangul: 0), two empty ones 2.
        let mut empty = new_document(NewDocument::default()).unwrap();
        assert_eq!(super::stored_paragraph_count(empty.inner.core.document()), 0);
        empty.apply(DocumentEdit::SplitParagraph { at: crate::TextPosition { paragraph: paragraph(0), byte: 0 } }).unwrap();
        assert_eq!(super::stored_paragraph_count(empty.inner.core.document()), 2);
    }

    #[test]
    fn a_hangul_file_s_other_summary_properties_keep_their_bytes_through_the_statistics() {
        let mut opened = open_document(FIELDS_HWP).unwrap();
        let before = stored(&opened).0.unwrap();
        let hangul = property(&before, 9).unwrap();
        assert!(!holds_string(&before, 9, super::SAVING_PROGRAM));
        assert!(opened.inner.stamp_save_statistics().unwrap());
        let after = stored(&open_document(&opened.encode(DocumentFormat::Hwp).unwrap()).unwrap()).0.unwrap();
        assert_ne!(property(&after, 9).unwrap(), hangul);
        assert!(holds_string(&after, 9, super::SAVING_PROGRAM));
        for pid in [1, 2, 3, 4, 5, 6, 8, 10, 11, 12, 13, 20, 0] {
            assert_eq!(property(&before, pid), property(&after, pid), "property {pid}");
        }
        assert!(!opened.inner.stamp_save_statistics().unwrap(), "unchanged the second time");
    }

    #[test]
    fn a_file_hangul_saved_keeps_its_created_time_through_a_stamp() {
        // Hangul wrote the HWP time with its fraction and the HWPX one in whole seconds.
        for (bytes, format, created) in [
            (FIELDS_HWP, DocumentFormat::Hwp, "2026-12-14T14:40:25.6470000Z"),
            (FIELDS_HWPX, DocumentFormat::Hwpx, "2026-12-14T14:40:25Z"),
        ] {
            let mut opened = open_document(bytes).unwrap();
            assert!(!opened.document_summary().unwrap().last_saved_by.is_empty());
            assert!(opened.stamp_save("시험 사용자", ticks("2026-12-17T07:50:00Z")).unwrap());
            let saved = open_document(&opened.encode(format).unwrap()).unwrap();
            assert_eq!(saved.document_summary().unwrap().last_saved_by, "시험 사용자", "{format:?}");
            let times = saved.inner.stored_times().unwrap();
            assert_eq!(times["created"]["utc"], created, "{format:?}");
            assert_eq!(times["modified"]["utc"], "2026-12-17T07:50:00Z", "{format:?}");
        }
    }

    #[test]
    fn an_empty_title_takes_the_first_body_text_as_hangul_s_save_does() {
        let paragraph = |index| BodyParagraph { section: 0, paragraph: index };
        let typed = |text: &str| {
            let mut document = new_document(NewDocument::default()).unwrap();
            let range = TextRange { paragraph: paragraph(0), bytes: 0..0 };
            document.apply(DocumentEdit::ReplaceText { range, replacement: text }).unwrap();
            document
        };
        // Hangul 2024 (12-17): "   앞 빈칸<tab>탭 뒤" gave "앞 빈칸"; 302 characters gave 256.
        assert_eq!(typed("요약 첫 문단 글").summary_title_from_body(), "요약 첫 문단 글");
        assert_eq!(typed("   앞 빈칸\t탭 뒤").summary_title_from_body(), "앞 빈칸");
        let long = format!("{} 끝", "가나다라마바사아자차".repeat(30));
        assert_eq!(typed(&long).summary_title_from_body(), long.chars().take(256).collect::<String>());
        // An empty first paragraph: the next one with text ("둘째에만 글"); no text, no title.
        let mut second = typed("둘째에만 글");
        second.apply(DocumentEdit::SplitParagraph { at: crate::TextPosition { paragraph: paragraph(0), byte: 0 } }).unwrap();
        assert_eq!(second.paragraph_text(paragraph(0)).unwrap(), "");
        assert_eq!(second.summary_title_from_body(), "둘째에만 글");
        assert_eq!(new_document(NewDocument::default()).unwrap().summary_title_from_body(), "");
        // Text before a field: Hangul's file with "날짜 " and a 날짜 field kept the title "날짜 ".
        assert_eq!(open_document(FIELDS_HWPX).unwrap().summary_title_from_body(), "날짜 ");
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

    /// The `version.xml` a document's next HWPX save writes, read back from that save.
    fn saved_version_xml(document: &crate::Document) -> String {
        let saved = open_document(&document.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        let xml = saved.inner.core.document().hwpx_aux_entry("version.xml").unwrap().to_vec();
        String::from_utf8(xml).unwrap()
    }

    const HANGUL_PROGRAM: &str = r#"application="Hancom Office Hangul" appVersion="13, 0, 0, 711 WIN32LEWindows_10""#;

    fn jueony_program() -> String {
        format!(r#"application="Jueony" appVersion="{}""#, super::SAVING_APP_VERSION)
    }

    #[test]
    fn version_xml_names_the_program_and_keeps_every_other_byte() {
        let hangul = String::from_utf8(
            open_document(FIELDS_HWPX).unwrap().inner.core.document().hwpx_aux_entry("version.xml").unwrap().to_vec(),
        ).unwrap();
        assert!(hangul.contains(HANGUL_PROGRAM), "{hangul}");
        let named = super::version_xml_naming(&hangul, "Jueony", "0.1.0").unwrap();
        assert_eq!(named, hangul.replace(HANGUL_PROGRAM, r#"application="Jueony" appVersion="0.1.0""#));
        // Missing attributes are added, single quotes kept, values escaped; no element, no change.
        assert_eq!(
            super::version_xml_naming("<v:HCFVersion xmlVersion='1.4' application='A'>", "J&\"", "1").unwrap(),
            r#"<v:HCFVersion xmlVersion='1.4' application='J&amp;&quot;' appVersion="1">"#,
        );
        assert_eq!(
            super::version_xml_naming(r#"<HCFVersion tagetApplication="WORDPROCESSOR"/>"#, "J", "1").unwrap(),
            r#"<HCFVersion tagetApplication="WORDPROCESSOR" application="J" appVersion="1"/>"#,
        );
        assert!(super::version_xml_naming("<custom-version/>", "J", "1").is_none());
        // A new document's version.xml is Hangul 2024's but for the program.
        assert_eq!(super::fresh_version_xml(), hangul.replace(HANGUL_PROGRAM, &jueony_program()));
    }

    #[test]
    fn saving_names_jueony_in_hwpx_version_xml_as_hangul_names_itself() {
        // Hangul 2024 (12-18) saved a file whose version.xml named another program with its own
        // name and version, every other attribute as it writes them; xmlVersion decides layout.
        let user = "시험 사용자";
        let now = ticks("2026-12-17T07:50:00Z");
        let mut new = new_document(NewDocument::default()).unwrap();
        assert!(!saved_version_xml(&new).contains("Jueony"), "the engine template before a save stamp");
        assert!(new.stamp_save(user, now).unwrap());
        let fresh = saved_version_xml(&new);
        assert!(fresh.contains(&jueony_program()) && fresh.contains(r#"xmlVersion="1.5""#), "{fresh}");
        assert!(!fresh.contains("Hancom"), "{fresh}");
        assert!(!new.stamp_save(user, now).unwrap(), "the same stamp changes nothing");

        // A file Hangul saved: unchanged until the save stamp, then only the program changes.
        let mut hangul = open_document(FIELDS_HWPX).unwrap();
        let read = saved_version_xml(&hangul);
        assert!(read.contains(HANGUL_PROGRAM), "{read}");
        assert!(hangul.stamp_save(user, now).unwrap());
        let stamped = saved_version_xml(&hangul);
        assert_eq!(stamped, read.replace(HANGUL_PROGRAM, &jueony_program()));
        let reopened = open_document(&hangul.encode(DocumentFormat::Hwpx).unwrap()).unwrap();
        assert_eq!(saved_version_xml(&reopened), stamped, "kept through a save that changes nothing");

        // A file read from HWP saved as HWPX takes the new document's version.xml.
        let mut hwp = open_document(FIELDS_HWP).unwrap();
        hwp.stamp_save(user, now).unwrap();
        assert_eq!(saved_version_xml(&hwp), super::fresh_version_xml());
        // The program in HWP's summary stays as it was (property 9).
        let summary = stored(&open_document(&hwp.encode(DocumentFormat::Hwp).unwrap()).unwrap()).0.unwrap();
        assert!(holds_string(&summary, 9, super::SAVING_PROGRAM));
    }
}
