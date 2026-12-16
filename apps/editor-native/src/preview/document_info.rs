//! 문서 정보: the document's summary strings and statistics.

use super::*;
use crate::document_info::{DocumentStatistics, LineRun, count_lines};

impl Preview {
    /// 문서 요약: 제목, 주제, 지은이, 키워드, 설명, and whether they can change.
    pub(crate) fn document_summary(&self) -> Option<([String; 5], bool)> {
        self.editor.document_summary(self.version).ok()
    }

    /// Replaces the summary strings as one undo step; true when they changed.
    pub(crate) fn set_document_summary(&mut self, values: &[String; 5]) -> Result<bool, DocumentError> {
        let before = self.editor.paragraph(self.version, self.caret.paragraph).map(str::to_owned).ok();
        let version = self.editor.set_document_summary(self.version, values)?;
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
    use super::caret_after_refresh;

    #[test]
    fn the_caret_keeps_its_place_when_a_summary_field_shows_new_text() {
        // 가[제목]나: the field before the caret grows, one after it shrinks.
        assert_eq!(caret_after_refresh("가옛나", "가새제목나", "가옛나".len()), "가새제목나".len());
        assert_eq!(caret_after_refresh("가옛제목나", "가새나", "가".len()), "가".len());
        assert_eq!(caret_after_refresh("가옛제목나", "가새나", "가옛".len()), "가새".len(), "inside the field: the nearest boundary");
        assert_eq!(caret_after_refresh("가나", "가나", 3), 3);
    }
}
