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
        let version = self.editor.set_document_summary(self.version, values)?;
        if version == self.version {
            return Ok(false);
        }
        let caret = self.caret;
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
