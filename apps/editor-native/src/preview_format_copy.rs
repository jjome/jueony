use super::*;

pub(crate) struct FormatCopyReview {
    owner: Arc<()>,
    version: DocumentVersion,
    source: TextPosition,
    anchor: TextPosition,
    caret: TextPosition,
}

impl FormatCopyReview {
    pub(crate) fn description(&self) -> String {
        format!(
            "{}구역 {}번째 본문 문단에서 복사한 글자·문단 모양을 선택한 {}–{}번째 문단에 적용합니다.",
            self.source.paragraph.section + 1, self.source.paragraph.index + 1,
            self.caret.paragraph.index.min(self.anchor.paragraph.index) + 1,
            self.caret.paragraph.index.max(self.anchor.paragraph.index) + 1,
        )
    }
}

impl Preview {
    fn check_format_copy_context(&self) -> Result<(), DocumentError> {
        if self.cell_has_focus() || self.cell_view_active() || self.merged_cell.is_some()
            || self.picture_focus.is_some() || self.equation_focus.is_some() || self.text_box_focus.is_some()
        {
            return Err(DocumentError::Unsupported);
        }
        Ok(())
    }

    pub(crate) fn capture_format_copy(&mut self) -> Result<(), DocumentError> {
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
        let updated = self.editor.copy_body_format(review.version, review.source, span.start, span.end)?;
        if updated != review.version {
            self.refresh_formatted_body(updated);
            self.set_body_selection(review.caret, review.anchor, true);
        }
        Ok(())
    }
}
