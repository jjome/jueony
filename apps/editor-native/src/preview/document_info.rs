//! 문서 정보: the document's summary strings and statistics.

use super::*;
use crate::document_info::{DocumentStatistics, LineRun, count_lines};

/// Where 날짜 stands among the summary strings.
pub(crate) const SUMMARY_DATE: usize = 5;

impl Preview {
    /// 문서 요약: 제목, 주제, 지은이, 키워드, 설명, 날짜, and whether they can change.
    pub(crate) fn document_summary(&self) -> Option<([String; 6], bool)> {
        self.editor.document_summary(self.version).ok()
    }

    /// Hangul 2024 fills an empty 날짜 when it saves (12-17: cleared, then saved, it showed the
    /// save's moment, in its `$date` fields too). True when the summary changed (one undo step).
    pub(crate) fn fill_empty_summary_date(&mut self, date: &str) -> Result<bool, DocumentError> {
        let Some((mut values, true)) = self.document_summary() else { return Ok(false) };
        if !values[SUMMARY_DATE].trim().is_empty() || self.content_read_only() {
            return Ok(false);
        }
        values[SUMMARY_DATE] = date.to_owned();
        self.set_document_summary(&values)
    }

    /// 사용자 정보 fields show `shown` (command, text): after 환경 설정's 사용자 정보 changed since
    /// this document last caught up (`phrases::user_info_generation`), as one undo step. True
    /// when a field changed.
    pub(crate) fn catch_up_user_info(&mut self, shown: impl FnOnce() -> Vec<(String, String)>) -> Result<bool, DocumentError> {
        let generation = crate::phrases::user_info_generation();
        if self.user_info_seen == generation {
            return Ok(false);
        }
        if self.content_read_only() {
            return Ok(false);
        }
        self.user_info_seen = generation;
        let shown = shown();
        self.refresh_fields_keeping_caret(|editor, version| editor.refresh_user_info_fields(version, &shown))
    }

    /// Replaces the summary strings as one undo step; true when they changed.
    pub(crate) fn set_document_summary(&mut self, values: &[String; 6]) -> Result<bool, DocumentError> {
        self.refresh_fields_keeping_caret(|editor, version| editor.set_document_summary(version, values))
    }

    /// Runs `edit`, which may give fields other text, keeping the caret beside its text.
    fn refresh_fields_keeping_caret(
        &mut self, edit: impl FnOnce(&mut Jueony, DocumentVersion) -> Result<DocumentVersion, DocumentError>,
    ) -> Result<bool, DocumentError> {
        let before = self.editor.paragraph(self.version, self.caret.paragraph).map(str::to_owned).ok();
        let version = edit(&mut self.editor, self.version)?;
        if version == self.version {
            return Ok(false);
        }
        // 문서 요약 fields show the new strings (as in Hangul 2024), so the caret's paragraph may
        // have changed around it.
        let mut caret = self.caret;
        if let (Some(before), Ok(after)) = (before, self.editor.paragraph(version, caret.paragraph)) {
            caret.byte = caret_after_refresh(&before, after, caret.byte);
        }
        self.apply_edit(Ok(EditReceipt { version, caret }));
        Ok(true)
    }

    /// 문서 통계: characters, words and paragraphs of the body text, lines and pages of the layout.
    pub(crate) fn document_statistics(&self) -> DocumentStatistics {
        let texts = self.body_paragraph_texts();
        let mut counts = DocumentStatistics::of_text(texts.iter().map(|(_, text)| text.as_str()));
        let pages = self.page_count().unwrap_or(0);
        counts.pages = pages as usize;
        if let Ok(layout) = self.editor.page_layout(self.version, 0..pages) {
            let runs: Vec<LineRun> = layout.pages.iter().flat_map(|page| {
                page.text.iter().filter(|run| !run.text.trim().is_empty()).map(move |run| LineRun {
                    page: page.index,
                    baseline: run.baseline_y,
                    left: run.bounds.x,
                    right: run.bounds.x + run.bounds.width,
                    size: run.font_size,
                })
            }).collect();
            counts.lines = count_lines(&runs);
        }
        counts
    }
}

/// 지은이 and 날짜 for a document Jueony makes now, as Hangul 2024 gives them (12-17: a new
/// document's 지은이 was the user, 날짜 the moment it was made); none in tests, which must not
/// read the user's settings or name.
pub(super) fn new_document_stamp() -> Option<(String, String)> {
    if cfg!(test) {
        return None;
    }
    let login = std::env::var("USERNAME").ok();
    Some((crate::phrases::summary_author(login), crate::document_info_dialog::now_summary_date()))
}

/// `values` with 지은이 `author` and 날짜 `date`; the other strings stay.
fn stamped(mut values: [String; 6], (author, date): &(String, String)) -> [String; 6] {
    values[2] = author.clone();
    values[SUMMARY_DATE] = date.clone();
    values
}

/// A document just made (`version`) takes `stamp`'s 지은이 and 날짜 without an edit.
pub(super) fn stamp_new_document(editor: &mut Jueony, version: DocumentVersion, stamp: &(String, String)) {
    if let Ok((values, true)) = editor.document_summary(version) {
        let _ = editor.stamp_document_summary(version, &stamped(values, stamp));
    }
}

/// A document begun from a 바탕 문서 (`version`): Hangul's help says such a document takes the
/// user's 지은이 and 사용자 정보 (`shown`), its 제목 staying. Returns the version after.
pub(super) fn start_from_template(
    editor: &mut Jueony, version: DocumentVersion, stamp: &(String, String), shown: &[(String, String)],
) -> DocumentVersion {
    let mut version = version;
    if let Ok((values, true)) = editor.document_summary(version) {
        version = editor.set_document_summary(version, &stamped(values, stamp)).unwrap_or(version);
    }
    editor.refresh_user_info_fields(version, shown).unwrap_or(version)
}

/// Where a caret at `byte` of `before` stands once fields in its paragraph show other text
/// (`after`): it keeps the text before it, else the text after it, else the nearest boundary.
fn caret_after_refresh(before: &str, after: &str, byte: usize) -> usize {
    let byte = byte.min(before.len());
    if !before.is_char_boundary(byte) {
        return 0;
    }
    if after.starts_with(&before[..byte]) {
        return byte;
    }
    let tail = &before[byte..];
    if after.ends_with(tail) {
        return after.len() - tail.len();
    }
    let mut at = byte.min(after.len());
    while !after.is_char_boundary(at) {
        at -= 1;
    }
    at
}

#[cfg(test)]
mod tests {
    use super::{Preview, SUMMARY_DATE, caret_after_refresh, stamped};

    #[test]
    fn a_new_document_takes_the_user_and_the_moment() {
        let values = ["제목", "주제", "옛 지은이", "키워드", "설명", "옛 날짜"].map(str::to_owned);
        let stamp = ("시험 사용자".to_owned(), "2026년 12월 17일 목요일 오전 8:34:47".to_owned());
        assert_eq!(stamped(values, &stamp), ["제목", "주제", "시험 사용자", "키워드", "설명", "2026년 12월 17일 목요일 오전 8:34:47"].map(str::to_owned));
        // The stamp is no edit: the version and the history stay.
        let mut preview = Preview::new().unwrap();
        let version = preview.version;
        super::stamp_new_document(&mut preview.editor, version, &stamp);
        assert_eq!(preview.version, version);
        let (summary, editable) = preview.document_summary().unwrap();
        assert!(editable);
        assert_eq!((summary[2].as_str(), summary[SUMMARY_DATE].as_str()), (stamp.0.as_str(), stamp.1.as_str()));
        assert!(!preview.has_unsaved_changes());
    }

    #[test]
    fn saving_fills_an_empty_date_and_user_info_fields_catch_up() {
        use jueony_editor_native::FieldInputSpec;
        let mut preview = Preview::new().unwrap();
        let (mut summary, _) = preview.document_summary().unwrap();
        summary[SUMMARY_DATE].clear();
        assert!(preview.set_document_summary(&summary).unwrap());
        let date = "2026년 12월 17일 목요일 오후 12:05:09";
        assert!(preview.fill_empty_summary_date(date).unwrap());
        assert_eq!(preview.document_summary().unwrap().0[SUMMARY_DATE], date);
        assert!(!preview.fill_empty_summary_date("다른 날짜").unwrap(), "only an empty date is filled");

        let field = FieldInputSpec::UserInfo { command: "$UserName".into(), shown: "옛 이름".into() };
        preview.insert_field_input(&field, false).unwrap();
        let text = |preview: &Preview| preview.editor.paragraph(preview.version, preview.caret.paragraph).unwrap().to_owned();
        assert_eq!(text(&preview), "옛 이름");
        let shown = || vec![("$UserName".to_owned(), "시험 사용자".to_owned())];
        // Nothing changed in 환경 설정 since the document came: the field keeps its text.
        assert!(!preview.catch_up_user_info(shown).unwrap());
        crate::phrases::save_preference_texts(&[(crate::phrases::USER_NAME, "시험 사용자".to_owned())]);
        assert!(preview.catch_up_user_info(shown).unwrap());
        assert_eq!(text(&preview), "시험 사용자");
        assert_eq!(preview.caret.byte, "시험 사용자".len(), "the caret stays after the field");
        assert!(!preview.catch_up_user_info(shown).unwrap(), "caught up already");
        let undone = preview.editor.undo(preview.version).unwrap();
        assert_eq!(preview.editor.paragraph(undone, preview.caret.paragraph), Ok("옛 이름"), "one undo step");
        crate::phrases::save_preference_texts(&[]);
    }

    #[test]
    fn the_caret_keeps_its_place_when_a_summary_field_shows_new_text() {
        // 가[제목]나: the field before the caret grows, one after it shrinks.
        assert_eq!(caret_after_refresh("가옛나", "가새제목나", "가옛나".len()), "가새제목나".len());
        assert_eq!(caret_after_refresh("가옛제목나", "가새나", "가".len()), "가".len());
        assert_eq!(caret_after_refresh("가옛제목나", "가새나", "가옛".len()), "가새".len(), "inside the field: the nearest boundary");
        assert_eq!(caret_after_refresh("가나", "가나", 3), 3);
    }
}
