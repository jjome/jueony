//! 쪽 테두리/배경 (쪽 > 쪽 테두리/배경) from the body caret: reading the caret section's setting and
//! applying the dialog's 설정 as one undo step.

use super::*;

impl Preview {
    /// 쪽 테두리/배경: the caret section's setting, that section and the section count.
    pub(crate) fn page_border_setting(&self) -> Option<(jueony_editor_native::PageBorderSetting, usize, usize)> {
        let section = self.caret.paragraph.section;
        let setting = self.editor.page_border_setting(self.version, section).ok().flatten()?;
        let count = (0..).take_while(|&index| self.editor.paragraph(self.version, Paragraph { section: index, index: 0 }).is_ok()).count();
        Some((setting, section, count.max(1)))
    }

    /// 쪽 테두리/배경's 설정 for a section or the whole document (`None`) as one undo step; true when
    /// something changed.
    pub(crate) fn set_page_border_setting(
        &mut self, section: Option<usize>, setting: &jueony_editor_native::PageBorderSetting,
    ) -> Result<bool, DocumentError> {
        let version = self.version;
        let updated = self.editor.set_page_border_setting(version, section, setting)?;
        if updated == version {
            return Ok(false);
        }
        self.cancel_pending_input();
        self.apply_edit(Ok(EditReceipt { version: updated, caret: self.caret }));
        Ok(true)
    }

    /// 쪽 테두리/배경's 적용 범위 새 구역으로: splits the section at the body caret and gives the new
    /// section `setting`, as one undo step; the caret goes to the new section's start.
    pub(crate) fn set_page_border_in_new_section(
        &mut self, setting: &jueony_editor_native::PageBorderSetting,
    ) -> Result<(), DocumentError> {
        let (version, at) = self.body_insertion()?;
        let receipt = self.editor.insert_section_break_with_page_border(version, at, setting)?;
        self.cancel_pending_input();
        self.apply_edit(Ok(receipt));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use jueony_editor_native::{PageBorderLine, PageFill, TableGradient};

    use super::Preview;

    #[test]
    fn a_page_border_applies_in_one_undo_step() {
        let mut preview = Preview::new().unwrap();
        for unit in "쪽 테두리".encode_utf16() {
            preview.committed_unit(unit);
        }
        let (start, section, count) = preview.page_border_setting().unwrap();
        assert_eq!((section, count), (0, 1));
        assert!(!start.entries.iter().any(|entry| entry.lines.iter().any(|line| line.kind != 0)), "a new document has no border");
        let mut changed = start.clone();
        changed.entries[0].lines = [PageBorderLine { kind: 2, width: 6, color: [0, 0, 255] }; 4];
        changed.entries[0].paper_based = true;
        changed.entries[0].offsets = [2834, 2834, 1417, 1417];
        changed.entries[0].fill = PageFill::Gradient(TableGradient {
            start: [255, 255, 255], end: [0, 0, 0], kind: 1, angle: 90, center_x: 0, center_y: 0, blur: 255, blur_center: 50,
        });
        changed.entries[0].fill_area = 1;
        changed.border_pages = 1;
        assert!(preview.set_page_border_setting(None, &changed).unwrap());
        assert!(!preview.set_page_border_setting(None, &changed).unwrap(), "the same setting is no new step");
        assert_eq!(preview.page_border_setting().unwrap().0, changed);
        preview.restore_history(false);
        assert_eq!(preview.page_border_setting().unwrap().0, start, "one undo takes the whole setting back");
        preview.restore_history(true);
        assert_eq!(preview.page_border_setting().unwrap().0, changed);
    }

    #[test]
    fn a_page_border_into_a_new_section_splits_at_the_caret_as_one_undo() {
        let mut preview = Preview::new().unwrap();
        for unit in "앞 구역".encode_utf16() {
            preview.committed_unit(unit);
        }
        // Hangul splits inside the paragraph (12-14, 주석 모양's 새 구역으로); put the caret before 구역.
        preview.move_horizontal(crate::selection::Direction::Left, false);
        preview.move_horizontal(crate::selection::Direction::Left, false);
        let (start, _, _) = preview.page_border_setting().unwrap();
        let mut changed = start.clone();
        changed.entries[0].fill = PageFill::Colour { face: [255, 255, 0], pattern: None };
        preview.set_page_border_in_new_section(&changed).unwrap();
        let (now, section, count) = preview.page_border_setting().unwrap();
        assert_eq!((section, count, now), (1, 2, changed));
        preview.restore_history(false);
        let (back, section, count) = preview.page_border_setting().unwrap();
        assert_eq!((section, count, back), (0, 1, start));
    }
}
