use super::*;
use jueony_editor_native::TablePagination;

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct TablePaginationTarget {
    version: DocumentVersion,
    page: u32,
    table: TableAddress,
    selection: CellViewLocation,
}

impl Preview {
    pub(crate) fn table_pagination_target(&self) -> Option<(TablePaginationTarget, TablePagination)> {
        let page = self.page()?.index;
        if let Some(focus) = self.cell_focus {
            if self.editor.cell_caret_rect(self.version, focus.caret).ok()?.page_index != page {
                return None;
            }
        }
        let (path, selection) = self.cell_view_location()?;
        if !path.owners().is_empty() {
            return None;
        }
        let table = path.root();
        let options = self.editor.table_pagination(self.version, table).ok()?;
        Some((TablePaginationTarget { version: self.version, page, table, selection }, options))
    }

    fn repeat_titles_context(&self, tab: u64) -> Result<crate::agent_review::agent_repeat_titles::RepeatTitlesContext, AgentEditError> {
        use crate::agent_review::agent_repeat_titles::RepeatTitlesContext;
        let (target, _) = self.table_pagination_target().ok_or(AgentEditError::ChangedContext)?;
        let CellViewLocation::Caret { cell, paragraph, byte } = target.selection else {
            return Err(AgentEditError::ChangedContext);
        };
        if self.cell_focus.is_some_and(|focus| focus.anchor.is_some_and(|anchor| anchor != focus.caret.byte)) {
            return Err(AgentEditError::ChangedContext);
        }
        Ok(RepeatTitlesContext { tab, byte, version: target.version, page: target.page, format: self.preferred_format(),
            cell: CellParagraph { table: target.table, row: cell.row, column: cell.column, paragraph: paragraph as usize },
        })
    }

    pub(crate) fn capture_agent_repeat_titles(&self, tab: u64)
        -> Result<crate::agent_review::agent_repeat_titles::RepeatTitlesTarget, AgentEditError>
    {
        crate::agent_review::agent_repeat_titles::RepeatTitlesTarget::capture(&self.editor, self.repeat_titles_context(tab)?)
    }

    pub(crate) fn check_agent_repeat_titles(
        &self, tab: u64, target: &crate::agent_review::agent_repeat_titles::RepeatTitlesTarget,
    ) -> Result<(), AgentEditError> {
        target.verify(&self.editor, self.repeat_titles_context(tab)?)
    }

    pub(crate) fn propose_agent_repeat_titles(
        &self, tab: u64, target: crate::agent_review::agent_repeat_titles::RepeatTitlesTarget,
    ) -> Result<(crate::agent_review::agent_repeat_titles::RepeatTitlesReview, crate::agent_review::AgentReviewText), AgentEditError> {
        target.propose(&self.editor, self.repeat_titles_context(tab)?)
    }

    pub(crate) fn apply_agent_repeat_titles(
        &mut self, tab: u64, approved: crate::agent_review::agent_repeat_titles::ApprovedRepeatTitles,
    ) -> Result<(), AgentEditError> {
        let context = self.repeat_titles_context(tab)?;
        let version = approved.apply(&mut self.editor, context)?;
        let caret = TextPosition { paragraph: context.cell.table.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version, caret }));
        Ok(())
    }

    pub(crate) fn apply_table_pagination(
        &mut self, target: TablePaginationTarget, options: TablePagination,
    ) -> Result<bool, DocumentError> {
        if !self.table_pagination_target().is_some_and(|(current, _)| current == target) {
            return Err(DocumentError::StaleVersion);
        }
        let version = self.editor.set_table_pagination(target.version, target.table, options)?;
        if version == target.version {
            return Ok(false);
        }
        let caret = TextPosition { paragraph: target.table.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version, caret }));
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a006_repeat_only_approval_rejects_nested_cell_focus() {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("nested.hwpx");
        std::fs::write(&path, include_bytes!("../tests/fixtures/g132-nested-span.hwpx")).unwrap();
        let mut preview = Preview::new().unwrap();
        preview.open_file(path).unwrap();
        let bounds = preview.page().unwrap().text.iter().find(|run| run.text == "왼쪽").unwrap().bounds;
        assert!(preview.begin_text_drag(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0).is_some());
        assert!(preview.has_nested_read_selection());
        assert!(preview.capture_agent_repeat_titles(1).is_err());
    }
}
