//! 찾아가기 (Alt+G): moves the caret to the start of a page or a section and shows that page.

use super::*;

impl Preview {
    /// How many sections the body has.
    pub(crate) fn body_section_count(&self) -> usize {
        (0..4096).take_while(|section| self.editor.paragraph(self.version, Paragraph { section: *section, index: 0 }).is_ok()).count()
    }

    /// The first body position of page `index` (0-based): the first body text the page shows,
    /// or the start of the first section for a page without body text.
    pub(crate) fn page_start_position(&self, index: u32) -> Result<TextPosition, DocumentError> {
        let page = document_page(&self.editor, self.version, index)?;
        let mut runs: Vec<_> = page.text.iter().filter(|run| !run.text.is_empty()).collect();
        runs.sort_by(|a, b| a.bounds.y.total_cmp(&b.bounds.y).then(a.bounds.x.total_cmp(&b.bounds.x)));
        for run in runs {
            let (x, y) = (run.bounds.x + run.bounds.width.min(0.5) / 2.0, run.bounds.y + run.bounds.height / 2.0);
            if let Ok(Some(at)) = self.editor.hit_test_body(self.version, index, x, y) {
                let start = TextPosition { paragraph: at.paragraph, byte: 0 };
                // A paragraph that began on an earlier page keeps the caret where this page starts.
                let on_page = self.editor.caret_rect(self.version, start).is_ok_and(|rect| rect.page_index == index);
                return Ok(if on_page { start } else { at });
            }
        }
        if index == 0 {
            return Ok(TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 });
        }
        Err(DocumentError::InvalidPageRange)
    }

    /// The start of section `section` (0-based).
    pub(crate) fn section_start_position(&self, section: usize) -> Result<TextPosition, DocumentError> {
        let paragraph = Paragraph { section, index: 0 };
        self.editor.paragraph(self.version, paragraph)?;
        Ok(TextPosition { paragraph, byte: 0 })
    }

    /// Puts the caret at `caret` and shows the page it is on.
    pub(crate) fn go_to_body_position(&mut self, caret: TextPosition) -> Result<(), DocumentError> {
        self.body_insertion()?;
        let index = self.editor.caret_rect(self.version, caret)?.page_index;
        let page = document_page(&self.editor, self.version, index)?;
        self.set_pointer_selection(caret, caret).ok_or(DocumentError::InvalidRange)?;
        self.clear_rectangle_focus();
        self.clear_picture_pair_focus();
        self.page = Some(page);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn go_to_finds_page_and_section_starts_in_a_blank_document() {
        let mut preview = Preview::new().unwrap();
        assert_eq!(preview.body_section_count(), 1);
        let start = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        assert_eq!(preview.page_start_position(0), Ok(start));
        assert_eq!(preview.section_start_position(0), Ok(start));
        assert!(preview.section_start_position(1).is_err());
        assert!(preview.page_start_position(5).is_err());
        assert_eq!(preview.go_to_body_position(start), Ok(()));
        assert_eq!(preview.page().map(|page| page.index), Some(0));
    }
}
