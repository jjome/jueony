use super::*;

thread_local! {
    /// 모양 복사: the 글자 모양 and 문단 모양 flags of the last copy.
    static FORMAT_COPY_PARTS: std::cell::Cell<(bool, bool)> = const { std::cell::Cell::new((true, true)) };
}

pub(crate) struct FormatCopyReview {
    owner: Arc<()>,
    version: DocumentVersion,
    source: TextPosition,
    anchor: TextPosition,
    caret: TextPosition,
}

impl FormatCopyReview {
    pub(crate) fn description(&self) -> String {
        let shapes = match FORMAT_COPY_PARTS.get() {
            (true, false) => "글자 모양",
            (false, true) => "문단 모양",
            _ => "글자·문단 모양",
        };
        format!(
            "{}구역 {}번째 본문 문단에서 복사한 {shapes}을 선택한 {}–{}번째 문단에 적용합니다.",
            self.source.paragraph.section + 1, self.source.paragraph.index + 1,
            self.caret.paragraph.index.min(self.anchor.paragraph.index) + 1,
            self.caret.paragraph.index.max(self.anchor.paragraph.index) + 1,
        )
    }
}

impl Preview {
    fn check_format_copy_context(&self) -> Result<(), DocumentError> {
        if self.cell_has_focus() || self.cell_view_active() || self.merged_cell.is_some()
            || self.has_picture_focus() || self.equation_focus.is_some() || self.text_box_focus.is_some()
        {
            return Err(DocumentError::Unsupported);
        }
        Ok(())
    }

    /// 모양 복사 of the chosen shapes only: 글자 모양 (`characters`), 문단 모양 (`paragraphs`) or both.
    pub(crate) fn capture_format_copy_parts(&mut self, characters: bool, paragraphs: bool) -> Result<(), DocumentError> {
        self.capture_format_copy()?;
        FORMAT_COPY_PARTS.set((characters, paragraphs));
        Ok(())
    }

    /// 복사한 모양 붙이기 on an F4 칸 단위 블록: the copied shapes go onto each line's part of the
    /// rectangle. Each range is its own edit, in document order.
    pub(crate) fn apply_format_copy_to_ranges(&mut self, ranges: &[TextRange]) -> Result<bool, DocumentError> {
        self.check_format_copy_context()?;
        let (version, source) = self.format_copy_source.ok_or(DocumentError::InvalidRange)?;
        if version != self.version {
            return Err(DocumentError::StaleVersion);
        }
        let (characters, paragraphs) = FORMAT_COPY_PARTS.get();
        let mut current = self.version;
        for range in ranges.iter().filter(|range| !range.bytes.is_empty()) {
            if range.paragraph.section != source.paragraph.section {
                return Err(DocumentError::InvalidRange);
            }
            let start = TextPosition { paragraph: range.paragraph, byte: range.bytes.start };
            let end = TextPosition { paragraph: range.paragraph, byte: range.bytes.end };
            current = self.editor.copy_body_format_parts(current, source, start, end, characters, paragraphs)?;
        }
        if current == self.version {
            return Ok(false);
        }
        self.refresh_formatted_body(current);
        // The copy source stays usable for the next block, as after a plain 모양 붙이기.
        self.format_copy_source = Some((self.version, source));
        Ok(true)
    }

    /// The cell paragraphs of a top-level table's F5 cell block, row by row.
    pub(crate) fn cell_block_paragraphs(&self) -> Option<Vec<jueony_editor_native::CellParagraph>> {
        let (path, location) = self.cell_view_location()?;
        let CellViewLocation::Block { anchor, focus } = location else { return None };
        if !path.owners().is_empty() {
            return None;
        }
        let table = path.root();
        let mut cells = Vec::new();
        for row in anchor.row.min(focus.row)..=anchor.row.max(focus.row) {
            for column in anchor.column.min(focus.column)..=anchor.column.max(focus.column) {
                for paragraph in 0.. {
                    let cell = jueony_editor_native::CellParagraph { table, row, column, paragraph };
                    if self.editor.cell_paragraph(self.version, cell).is_err() {
                        break;
                    }
                    cells.push(cell);
                }
            }
        }
        Some(cells)
    }

    /// 복사한 모양 붙이기 on an F5 cell block (F5→Alt+C), as in Hangul.
    pub(crate) fn apply_format_copy_to_cell_block(&mut self) -> Result<bool, DocumentError> {
        let (version, source) = self.format_copy_source.ok_or(DocumentError::InvalidRange)?;
        if version != self.version {
            return Err(DocumentError::StaleVersion);
        }
        let cells = self.cell_block_paragraphs().ok_or(DocumentError::InvalidRange)?;
        let (characters, paragraphs) = FORMAT_COPY_PARTS.get();
        let updated = self.editor.copy_body_format_to_cells(self.version, source, &cells, characters, paragraphs)?;
        if updated == self.version {
            return Ok(false);
        }
        self.refresh_formatted_body(updated);
        self.format_copy_source = Some((self.version, source));
        Ok(true)
    }

    pub(crate) fn capture_format_copy(&mut self) -> Result<(), DocumentError> {
        FORMAT_COPY_PARTS.set((true, true));
        self.check_format_copy_context()?;
        let at = self.selection.span(self.caret).map_err(|_| DocumentError::InvalidRange)?
            .map_or(self.caret, |span| span.start);
        self.editor.check_body_format_source(self.version, at)?;
        self.format_copy_source = Some((self.version, at));
        Ok(())
    }

    pub(crate) fn review_format_copy(&self) -> Result<FormatCopyReview, DocumentError> {
        self.check_format_copy_context()?;
        let (version, source) = self.format_copy_source.ok_or(DocumentError::InvalidRange)?;
        if version != self.version {
            return Err(DocumentError::StaleVersion);
        }
        let anchor = self.selection.anchor().ok_or(DocumentError::InvalidRange)?;
        let caret = self.caret;
        if anchor == caret || anchor.paragraph.section != caret.paragraph.section
            || source.paragraph.section != caret.paragraph.section
        {
            return Err(DocumentError::InvalidRange);
        }
        Ok(FormatCopyReview { owner: self.formatting_owner.clone(), version, source, anchor, caret })
    }

    pub(crate) fn apply_format_copy(&mut self, review: FormatCopyReview) -> Result<(), DocumentError> {
        if !Arc::ptr_eq(&self.formatting_owner, &review.owner) || self.version != review.version {
            return Err(DocumentError::StaleVersion);
        }
        let current = self.review_format_copy()?;
        if (review.source, review.anchor, review.caret) != (current.source, current.anchor, current.caret) {
            return Err(DocumentError::InvalidRange);
        }
        let span = self.selection.span(self.caret).map_err(|_| DocumentError::InvalidRange)?
            .ok_or(DocumentError::InvalidRange)?;
        let (characters, paragraphs) = FORMAT_COPY_PARTS.get();
        let updated = self.editor.copy_body_format_parts(review.version, review.source, span.start, span.end, characters, paragraphs)?;
        if updated != review.version {
            self.refresh_formatted_body(updated);
            self.set_body_selection(review.caret, review.anchor, true);
        }
        Ok(())
    }
}
