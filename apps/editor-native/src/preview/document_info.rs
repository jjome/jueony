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
    /// save's moment, in its `$date` fields too), and an empty 제목 with the first body text
    /// (12-17: "요약 첫 문단 글"; a document without text kept an empty 제목). True when the
    /// summary changed (one undo step, its `$title`/`$date` fields with it).
    pub(crate) fn fill_empty_summary(&mut self, date: &str) -> Result<bool, DocumentError> {
        let Some((mut values, true)) = self.document_summary() else { return Ok(false) };
        if self.content_read_only() {
            return Ok(false);
        }
        if values[SUMMARY_DATE].trim().is_empty() {
            values[SUMMARY_DATE] = date.to_owned();
        }
        if values[0].trim().is_empty() {
            let title = self.summary_title_from_body();
            if !title.is_empty() {
                values[0] = title;
            }
        }
        self.set_document_summary(&values)
    }

    /// The 제목 Hangul 2024 gives an empty one on saving or opening 문서 정보: the first body text.
    pub(crate) fn summary_title_from_body(&self) -> String {
        self.editor.summary_title_from_body(self.version).unwrap_or_default()
    }

    /// Hangul 2024 writes 마지막 저장한 사람 (the user), the save's moment as the modified time
    /// and, for a file that has none, a created time into the summary each time it saves (12-17).
    /// Called just before the document is encoded; not an edit. Tests stamp with their own user.
    pub(crate) fn stamp_summary_for_save(&mut self) {
        if let Some((user, now)) = save_stamp() {
            // 저장할 때 개인 정보 지우기: the file names the program, not the person.
            let user = if crate::phrases::preference(crate::phrases::REMOVE_PERSONAL) { "Jueony".to_owned() } else { user };
            self.refresh_stored_items(&user, now);
            self.stamp_summary_with(&user, now);
        }
    }

    /// 마지막 저장한 사람, 마지막 저장한 날짜 and 만든 날짜 fields (문서 속성 삽입) show what this save
    /// stores, as one undo step of a document that has one that differs.
    fn refresh_stored_items(&mut self, user: &str, now: u64) {
        if self.content_read_only() {
            return;
        }
        let created = self.document_properties().into_iter().find(|(name, _)| name == "만든 날짜")
            .and_then(|(_, value)| crate::document_info::stored_time(&value));
        let now = crate::document_info::ticks_time(now);
        let mut shown = vec![("$createtime".to_owned(), created.unwrap_or_else(|| now.clone())), ("$modifiedtime".to_owned(), now)];
        if !user.trim().is_empty() {
            shown.push(("$lastsaveby".to_owned(), user.trim().to_owned()));
        }
        let _ = self.refresh_fields_keeping_caret(|editor, version| editor.refresh_user_info_fields(version, &shown));
    }

    /// 저장할 때 개인 정보 지우기: empties 지은이 before a save, as one undo step.
    pub(crate) fn remove_personal_information(&mut self) -> Result<bool, DocumentError> {
        let Some((mut values, true)) = self.document_summary() else { return Ok(false) };
        if self.content_read_only() || values[2].is_empty() {
            return Ok(false);
        }
        values[2].clear();
        self.set_document_summary(&values)
    }

    /// 한글 문서(*.hwp) 압축 저장 for a changed document's next save; an unchanged one keeps its bytes.
    pub(crate) fn prepare_compression(&mut self, compressed: bool) {
        if !self.content_read_only() && self.has_unsaved_changes() {
            let _ = self.editor.set_hwp_compression(self.version, compressed);
        }
    }

    /// 사용자 지정: the document's own name and value pairs.
    pub(crate) fn custom_properties(&self) -> Vec<(String, String)> {
        self.editor.custom_properties(self.version).unwrap_or_default()
    }

    /// Replaces the 사용자 지정 pairs as one undo step; true when they changed.
    pub(crate) fn set_custom_properties(&mut self, properties: &[(String, String)]) -> Result<bool, DocumentError> {
        self.refresh_fields_keeping_caret(|editor, version| editor.set_custom_properties(version, properties))
    }

    /// 글꼴 정보's rows: every font the document names, its state on this computer, and what stands in.
    pub(crate) fn font_rows(&self) -> Vec<String> {
        let fonts = self.editor.document_fonts(self.version).unwrap_or_default();
        let missing = crate::font_check::missing_fonts(fonts.iter().map(|font| font.name.clone()));
        fonts.into_iter().map(|font| {
            let state = if font.embedded { "문서에 포함" } else if missing.contains(&font.name) { "없음" } else { "설치됨" };
            let used = if font.used { "사용" } else { "등록만 됨" };
            let substitute = font.substitute.map_or_else(String::new, |name| format!(" (대체 글꼴: {name})"));
            format!("{}{substitute}\t{used} · {state}", font.name)
        }).collect()
    }

    /// 그림 정보's rows: every picture's name, format, pixel and shown size, and file size.
    pub(crate) fn picture_rows(&self) -> Vec<String> {
        self.editor.document_picture_files(self.version).unwrap_or_default().into_iter().map(|picture| {
            let mut kind = if picture.format.is_empty() { "형식 모름".to_owned() } else { picture.format };
            if picture.pixels.0 > 0 {
                kind.push_str(&format!(" {}×{}", picture.pixels.0, picture.pixels.1));
            }
            let mut facts = vec![if picture.linked {
                "연결됨".to_owned()
            } else {
                let size = crate::document_info::file_size(picture.bytes);
                size.split(" (").next().unwrap_or_default().to_owned()
            }];
            if picture.shown.0 > 0 {
                let mm = |units: u32| f64::from(units) * 25.4 / 7200.0;
                facts.push(format!("{:.1}×{:.1}mm", mm(picture.shown.0), mm(picture.shown.1)));
            }
            format!("{}\t{kind}\t{}", picture.name, facts.join(" · "))
        }).collect()
    }

    /// Stamps `user` and `now` (FILETIME ticks, UTC) for a save; true when the summary changed.
    pub(crate) fn stamp_summary_with(&mut self, user: &str, now: u64) -> bool {
        !self.content_read_only() && matches!(self.editor.stamp_save(self.version, user, now), Ok(true))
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

/// 마지막 저장한 사람 and the moment of a save: the user as 지은이 of a new document names them
/// (Hangul 2024 wrote the same name for both), none in tests, which must not read the user's
/// settings or name.
fn save_stamp() -> Option<(String, u64)> {
    if cfg!(test) {
        return None;
    }
    let login = std::env::var("USERNAME").ok();
    Some((crate::phrases::summary_author(login), crate::document_info_dialog::now_file_time()))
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
    // Hangul 2024's CreatedDate is the moment a document was made (12-17), not its template's.
    let _ = editor.stamp_created(version, crate::document_info_dialog::now_file_time());
}

/// A document begun from a 바탕 문서 (`version`): Hangul's help says such a document takes the
/// user's 지은이 and 사용자 정보 (`shown`), its 제목 staying. Returns the version after.
pub(super) fn start_from_template(
    editor: &mut Jueony, version: DocumentVersion, stamp: &(String, String), shown: &[(String, String)],
) -> DocumentVersion {
    let mut version = version;
    let _ = editor.stamp_created(version, crate::document_info_dialog::now_file_time());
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
        assert!(preview.fill_empty_summary(date).unwrap());
        assert_eq!(preview.document_summary().unwrap().0[SUMMARY_DATE], date);
        assert!(!preview.fill_empty_summary("다른 날짜").unwrap(), "only an empty date is filled");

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
    fn saving_fills_an_empty_title_and_stamps_who_saved_it() {
        let mut preview = Preview::new().unwrap();
        for unit in "   요약 첫 문단 글".encode_utf16() {
            preview.committed_unit(unit);
        }
        let (mut summary, _) = preview.document_summary().unwrap();
        summary[0].clear();
        preview.set_document_summary(&summary).unwrap();
        // Hangul 2024 (12-17) saved an empty 제목 as the first body text, its leading blanks left out.
        assert!(preview.fill_empty_summary("2026년 12월 17일 목요일 오후 4:43:14").unwrap());
        assert_eq!(preview.document_summary().unwrap().0[0], "요약 첫 문단 글");
        preview.restore_history(false);
        assert_eq!(preview.document_summary().unwrap().0[0], "", "one undo step");
        preview.restore_history(true);
        assert_eq!(preview.document_summary().unwrap().0[0], "요약 첫 문단 글");
        // A set 제목 stays as it is.
        assert!(!preview.fill_empty_summary("다른 날짜").unwrap());

        // The save's stamp is no edit; the file holds 마지막 저장한 사람 and the save's moment.
        let version = preview.version;
        let now = crate::document_info_dialog::whole_seconds(134_419_670_049_660_000);
        assert_eq!(now, 134_419_670_040_000_000);
        assert!(preview.stamp_summary_with("시험 사용자", now));
        assert_eq!(preview.version, version);
        assert!(!preview.stamp_summary_with("시험 사용자", now), "the same stamp changes nothing");
        // Hangul 2024 also stores the page and paragraph counts on saving (12-17): a new paragraph
        // gives the same user and moment a stamp to write, still no edit.
        assert!(preview.committed_unit(13));
        let version = preview.version;
        assert!(preview.stamp_summary_with("시험 사용자", now));
        assert_eq!(preview.version, version);
        assert!(!preview.stamp_summary_with("시험 사용자", now));
        let scratch = tempfile::tempdir().unwrap();
        for extension in ["hwp", "hwpx"] {
            let path = scratch.path().join(format!("summary.{extension}"));
            preview.save_new_file(path.clone()).unwrap();
            let mut reopened = Preview::new().unwrap();
            reopened.open_file(path).unwrap();
            assert_eq!(reopened.editor.document_last_saved_by(reopened.version).unwrap(), "시험 사용자", "{extension}");
            assert_eq!(reopened.document_summary().unwrap().0[0], "요약 첫 문단 글", "{extension}");
        }
        // Hangul 2024 names itself in HWPX version.xml on saving (12-18); Jueony names itself,
        // keeping the OWPML version Hangul lays the file out by.
        let file = std::fs::File::open(scratch.path().join("summary.hwpx")).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let mut version = String::new();
        std::io::Read::read_to_string(&mut archive.by_name("version.xml").unwrap(), &mut version).unwrap();
        assert!(version.contains(r#"application="Jueony""#) && version.contains(r#"xmlVersion="1.5""#), "{version}");
        assert!(!version.contains("Hancom"), "{version}");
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
