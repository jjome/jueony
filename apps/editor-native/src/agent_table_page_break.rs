use jueony_editor_native::{CellTextPosition, DocumentVersion, Jueony, TablePageBreak, TablePagination};

use super::{
    AgentEditError, AgentReviewText, SplitPrimaryTarget, agent_repeat_titles::RepeatTitlesContext,
    document_error, preflight_document, verify_copy,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct PageBreakContext {
    pub(crate) table: RepeatTitlesContext,
    pub(crate) byte: usize,
}

impl PageBreakContext {
    pub(crate) fn caret(self) -> CellTextPosition {
        CellTextPosition { paragraph: self.table.cell, byte: self.byte }
    }

    fn check_page(self, editor: &Jueony, version: DocumentVersion) -> Result<(), AgentEditError> {
        let page = self.table.page;
        let caret = editor.cell_caret_rect(version, self.caret()).map_err(document_error)?;
        let layout = editor.page_layout(version, page..page + 1).map_err(document_error)?;
        let cell = self.table.cell;
        if caret.page_index != page || !layout.pages.iter().any(|page| page.table_cells.iter().any(|region| {
            region.table == cell.table && (region.row, region.column) == (cell.row, cell.column)
        }) && !page.merged_cells.iter().any(|region| region.table == cell.table)) {
            return Err(AgentEditError::ProtectedRange);
        }
        Ok(())
    }
}

pub(crate) struct PageBreakReview {
    context: PageBreakContext,
    seal: SplitPrimaryTarget,
    before: TablePagination,
    after: TablePagination,
}

pub(crate) struct ApprovedPageBreak(PageBreakReview);

impl PageBreakReview {
    pub(crate) fn prepare(editor: &Jueony, context: PageBreakContext, mode: TablePageBreak)
        -> Result<(Self, AgentReviewText), AgentEditError>
    {
        let RepeatTitlesContext { version, page, cell, format, .. } = context.table;
        context.check_page(editor, version)?;
        let before = editor.table_pagination(version, cell.table).map_err(document_error)?;
        if before.page_break == mode {
            return Err(AgentEditError::InvalidRange);
        }
        let after = TablePagination { page_break: mode, ..before };
        let seal = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        preflight_document(editor, version, format,
            |copy, version| {
                let edited = copy.set_table_pagination(version, cell.table, after).map_err(document_error)?;
                context.check_page(copy, edited)?;
                Ok(edited)
            },
            |copy, edited, path| copy.save_new_file(edited, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            |source, source_version, reopened, saved| {
                verify_copy(source, source_version, reopened, saved)?;
                if source.table_pagination(source_version, cell.table).map_err(document_error)?
                    != reopened.table_pagination(saved, cell.table).map_err(document_error)?
                {
                    return Err(AgentEditError::PreflightReadback);
                }
                context.check_page(reopened, saved)
            },
        )?;
        let label = |mode| match mode {
            TablePageBreak::None => "나누지 않음",
            TablePageBreak::Cell => "셀 단위로 나눔",
            TablePageBreak::Row => "행 단위로 나눔",
        };
        let location = format!("{}쪽 · {}행 {}열 · 제목 {}행", u64::from(page) + 1,
            u32::from(cell.row) + 1, u32::from(cell.column) + 1, before.header_rows);
        let text = AgentReviewText {
            before: format!("{location} · {}", label(before.page_break)),
            after: format!("{location} · {}", label(after.page_break)),
            changed: 1,
        };
        Ok((Self { context, seal, before, after }, text))
    }

    pub(crate) fn respond(self, accepted: bool) -> Option<ApprovedPageBreak> {
        accepted.then_some(ApprovedPageBreak(self))
    }

    pub(crate) fn verify(&self, editor: &Jueony, live: PageBreakContext) -> Result<(), AgentEditError> {
        if self.context != live {
            return Err(AgentEditError::ChangedContext);
        }
        let RepeatTitlesContext { version, page, cell, format, .. } = live.table;
        self.seal.verify(editor, version, page, Some(cell), format)?;
        live.check_page(editor, version)?;
        if editor.table_pagination(version, cell.table).map_err(document_error)? != self.before {
            return Err(AgentEditError::ChangedContext);
        }
        Ok(())
    }
}

impl ApprovedPageBreak {
    pub(crate) fn apply(self, editor: &mut Jueony, live: PageBreakContext) -> Result<DocumentVersion, AgentEditError> {
        self.0.verify(editor, live)?;
        editor.set_table_pagination(live.table.version, live.table.cell.table, self.0.after).map_err(document_error)
    }
}
