use super::*;
use crate::agent_review::agent_table_page_break::{ApprovedPageBreak, PageBreakContext, PageBreakReview};
use jueony_editor_native::{TablePageBreak, TablePagination};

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

    pub(crate) fn repeat_titles_context(&self, tab: u64) -> Result<crate::agent_review::agent_repeat_titles::RepeatTitlesContext, AgentEditError> {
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

    pub(crate) fn capture_agent_assign_titles(
        &self, context: crate::agent_review::agent_repeat_titles::RepeatTitlesContext, options: TablePagination,
    ) -> Result<crate::agent_review::agent_repeat_titles::RepeatTitlesTarget, AgentEditError> {
        if self.repeat_titles_context(context.tab)? != context {
            return Err(AgentEditError::ChangedContext);
        }
        crate::agent_review::agent_repeat_titles::RepeatTitlesTarget::capture_assignment(&self.editor, context, options)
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
        let assignment = approved.is_assignment();
        let version = approved.apply(&mut self.editor, context)?;
        if assignment {
            self.publish_cell_caret(version, CellTextPosition { paragraph: context.cell, byte: context.byte as usize });
            return Ok(());
        }
        let caret = TextPosition { paragraph: context.cell.table.anchor, byte: 0 };
        self.apply_edit(Ok(EditReceipt { version, caret }));
        Ok(())
    }

    pub(crate) fn agent_page_break_context(&self, tab: u64) -> Result<PageBreakContext, AgentEditError> {
        let table = self.repeat_titles_context(tab)?;
        Ok(PageBreakContext { table, byte: table.byte as usize })
    }

    pub(crate) fn check_agent_table_page_break(&self, tab: u64, review: &PageBreakReview) -> Result<(), AgentEditError> {
        review.verify(&self.editor, self.agent_page_break_context(tab)?)
    }

    pub(crate) fn prepare_agent_table_page_break(&self, tab: u64, mode: TablePageBreak)
        -> Result<(PageBreakReview, crate::agent_review::AgentReviewText), AgentEditError>
    {
        PageBreakReview::prepare(&self.editor, self.agent_page_break_context(tab)?, mode)
    }

    pub(crate) fn apply_agent_table_page_break(&mut self, tab: u64, approval: ApprovedPageBreak)
        -> Result<(), AgentEditError>
    {
        let context = self.agent_page_break_context(tab)?;
        let version = approval.apply(&mut self.editor, context)?;
        self.publish_cell_caret(version, context.caret());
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
        assert!(preview.prepare_agent_table_page_break(1, TablePageBreak::Cell).is_err());
    }

    #[test]
    fn a007_page_break_only_approval_keeps_cell_page_and_title_flags() {
        use crate::{agent_edit_controller::{ReviewApplication, ReviewDecision}, model_session::ModelSession};
        use jueony_editor_native::{
            CellTextRange, ReplaceCellText, document_history::WorkspaceHistory,
            workspaces::{WorkspaceChange, WorkspaceCommand, WorkspaceStore},
        };
        use std::cell::RefCell;
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path().join("work");
        std::fs::create_dir(&root).unwrap();
        let mut store = WorkspaceStore::open(scratch.path()).unwrap();
        let WorkspaceChange::WorkspaceCreated(workspace) =
            store.apply(WorkspaceCommand::CreateWorkspace { name: "A" }).unwrap() else { panic!() };
        store.set_work_root(workspace, Some(&root)).unwrap();
        let mut author = jueony_editor_native::open();
        let blank = author.create_document().unwrap();
        let anchor = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let seeded = author.insert_table(blank, anchor, 2, 2).unwrap();
        let table = (0..3).find_map(|index| author.tables(seeded, Paragraph { section: 0, index }).ok()?.first().copied()).unwrap();
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        let other = CellParagraph { row: 1, column: 1, ..cell };
        let seeded = author.replace_cell_text(ReplaceCellText { version: seeded,
            range: CellTextRange { paragraph: cell, bytes: 0..0 }, replacement: "제목",
        }).unwrap().version;
        let seeded = author.replace_cell_text(ReplaceCellText { version: seeded,
            range: CellTextRange { paragraph: other, bytes: 0..0 }, replacement: "이웃값",
        }).unwrap().version;
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            for (old, new) in [(TablePageBreak::Row, TablePageBreak::None),
                (TablePageBreak::None, TablePageBreak::Cell), (TablePageBreak::Cell, TablePageBreak::Row)] {
                let before = TablePagination { page_break: old, header_rows: 1, repeat_header: true };
                let revision = author.open_document(&author.encode_document(seeded, format).unwrap()).unwrap();
                let revision = author.set_table_pagination(revision, table, before).unwrap();
                let input = root.join(format!("input-{old:?}.{extension}"));
                let bytes = author.encode_document(revision, format).unwrap();
                std::fs::write(&input, &bytes).unwrap();
                let mut preview = Preview::new().unwrap();
                preview.open_file(input.clone()).unwrap();
                let version = preview.version;
                let caret = CellTextPosition { paragraph: cell, byte: "제".len() };
                preview.publish_cell_caret(version, caret);
                let page = preview.page().unwrap().index;
                let selection = preview.cell_view_location().unwrap();
                assert!(matches!(preview.prepare_agent_table_page_break(4, old), Err(AgentEditError::InvalidRange)));
                let mut wrong_page = preview.agent_page_break_context(4).unwrap();
                wrong_page.table.page += 1;
                assert!(PageBreakReview::prepare(&preview.editor, wrong_page, new).is_err());
                let prepare = |preview: &Preview| preview.prepare_agent_table_page_break(4, new).unwrap().0;
                assert!(prepare(&preview).respond(false).is_none());
                assert_eq!(preview.editor.undo(version), Err(DocumentError::HistoryUnavailable));
                let wrong_tab = prepare(&preview).respond(true).unwrap();
                assert!(matches!(preview.apply_agent_table_page_break(5, wrong_tab), Err(AgentEditError::ChangedContext)));
                let wrong_caret = prepare(&preview).respond(true).unwrap();
                preview.publish_cell_caret(version, CellTextPosition { byte: 0, ..caret });
                assert!(matches!(preview.apply_agent_table_page_break(4, wrong_caret), Err(AgentEditError::ChangedContext)));
                preview.publish_cell_caret(version, caret);
                let stale = prepare(&preview).respond(true).unwrap();
                let session = ModelSession::default();
                let (review, text) = preview.prepare_agent_table_page_break(4, new).unwrap();
                let approval = session.prepare_table_page_break(&preview, 4, review, text).unwrap().0;
                assert!(matches!(session.resolve_document_review(approval, Ok(true)), ReviewDecision::Queue));
                let preview = RefCell::new(preview);
                assert!(matches!(session.apply_document_review(
                    approval, &preview, Some(4), || false, || unreachable!(), || Ok(Some(scratch.path().to_owned())),
                ), ReviewApplication::Changed));
                let mut preview = preview.into_inner();
                let edited = preview.version;
                assert_eq!(edited.revision, version.revision + 1);
                assert_eq!(preview.page().unwrap().index, page);
                assert_eq!(preview.cell_view_location(), Some(selection));
                assert!(matches!(preview.apply_agent_table_page_break(4, stale), Err(AgentEditError::ChangedContext)));

                let format = preview.preferred_format();
                let id = preview.editor.workspace_history_document_id(edited, &mut store, workspace).unwrap().unwrap();
                let history = WorkspaceHistory::open(&mut store, workspace).unwrap();
                let versions = history.versions(&id, format).unwrap();
                let [event] = versions.as_slice() else { panic!("expected one approved event") };
                let previous = history.read_before_version(&id, format, &event.id).unwrap().unwrap();
                let current = history.read_version(&id, format, &event.id).unwrap().unwrap();
                let mut archived = jueony_editor_native::open();
                let previous = archived.open_document(&previous).unwrap();
                let current = archived.open_document(&current).unwrap();
                assert_eq!(archived.table_pagination(previous, table), Ok(before));
                assert_eq!(archived.table_pagination(current, table), Ok(TablePagination { page_break: new, ..before }));
                assert_eq!(archived.cell_paragraph(current, other), Ok("이웃값"));

                let copy = scratch.path().join(format!("copy-{old:?}.{extension}"));
                preview.editor.save_new_file(edited, copy.clone()).unwrap();
                let mut reader = jueony_editor_native::open();
                let saved = reader.open_file(copy).unwrap();
                assert_eq!(reader.table_pagination(saved, table), Ok(TablePagination { page_break: new, ..before }));
                assert_eq!(reader.cell_caret_rect(saved, caret).unwrap().page_index, page);
                assert_eq!(reader.cell_paragraph(saved, cell), Ok("제목"));
                assert_eq!(reader.cell_paragraph(saved, other), Ok("이웃값"));
                let undone = preview.editor.undo(edited).unwrap();
                assert_eq!(preview.editor.table_pagination(undone, table), Ok(before));
                assert_eq!(preview.editor.undo(undone), Err(DocumentError::HistoryUnavailable));
                assert_eq!(std::fs::read(input).unwrap(), bytes);
                println!("{format:?} {old:?} → {new:?}: saved, caret and titles preserved, one Undo");
            }
        }

        let merged = scratch.path().join("merged.hwpx");
        std::fs::write(&merged, include_bytes!("../tests/fixtures/split-merged-heading.hwpx")).unwrap();
        let mut preview = Preview::new().unwrap();
        preview.open_file(merged).unwrap();
        let version = preview.version;
        let table = preview.editor.tables(version, Paragraph { section: 0, index: 36 }).unwrap()[0];
        let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
        preview.publish_cell_caret(version, CellTextPosition { paragraph: cell, byte: 0 });
        assert!(preview.prepare_agent_table_page_break(4, TablePageBreak::Cell).is_err());
        assert_eq!(preview.editor.undo(version), Err(DocumentError::HistoryUnavailable));
    }
}
