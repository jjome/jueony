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
    mode: TablePageBreak,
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
        let seal = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        preflight_document(editor, version, format,
            |copy, version| {
                if copy.table_pagination(version, cell.table).map_err(document_error)? != before {
                    return Err(AgentEditError::PreflightReadback);
                }
                let edited = copy.set_table_page_break(version, cell.table, mode).map_err(document_error)?;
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
            after: format!("{location} · {}", label(mode)),
            changed: 1,
        };
        Ok((Self { context, seal, before, mode }, text))
    }

    pub(crate) fn respond(self, accepted: bool) -> Option<ApprovedPageBreak> {
        accepted.then_some(ApprovedPageBreak(self))
    }

    /// The page break mode of the table, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        use crate::review_structure::{StructureKind, StructureUnit};
        let RepeatTitlesContext { page, cell, .. } = self.context.table;
        let location = format!("{}쪽 · {}행 {}열 · 제목 {}행", u64::from(page) + 1,
            u32::from(cell.row) + 1, u32::from(cell.column) + 1, self.before.header_rows);
        let label = |mode: TablePageBreak| format!("쪽 나눔 {}", match mode {
            TablePageBreak::None => "나누지 않음",
            TablePageBreak::Cell => "셀 단위",
            TablePageBreak::Row => "행 단위",
        });
        vec![StructureUnit::replace(StructureKind::Table, &location, &label(self.before.page_break), &label(self.mode))]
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
        editor.set_table_page_break(live.table.version, live.table.cell.table, self.0.mode).map_err(document_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{CellParagraph, DocumentFormat, Paragraph, TextPosition, open};

    #[test]
    fn approval_applies_the_same_page_break_as_preflight_in_both_formats() {
        let mut seed = open();
        let blank = seed.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let inserted = seed.insert_table(blank, at, 2, 2).unwrap();
        let table = (0..3).find_map(|index| seed.tables(inserted, Paragraph { section: 0, index }).ok()?.first().copied()).unwrap();
        let before = TablePagination { page_break: TablePageBreak::Row, header_rows: 1, repeat_header: true };
        let seeded = seed.set_table_pagination(inserted, table, before).unwrap();
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let scratch = tempfile::tempdir().unwrap();
            let source = scratch.path().join(format!("input.{extension}"));
            let bytes = seed.encode_document(seeded, format).unwrap();
            std::fs::write(&source, &bytes).unwrap();
            let mut editor = open();
            let version = editor.open_file(source.clone()).unwrap();
            let cell = CellParagraph { table, row: 0, column: 0, paragraph: 0 };
            let context = PageBreakContext {
                table: RepeatTitlesContext { tab: 1, version, page: 0, cell, byte: 0, format },
                byte: 0,
            };
            let prepare = |editor: &Jueony| PageBreakReview::prepare(editor, context, TablePageBreak::Cell).unwrap().0;
            assert!(prepare(&editor).respond(false).is_none());
            let other_tab = PageBreakContext { table: RepeatTitlesContext { tab: 2, ..context.table }, ..context };
            assert!(matches!(prepare(&editor).respond(true).unwrap().apply(&mut editor, other_tab),
                Err(AgentEditError::ChangedContext)));
            assert!(editor.undo(version).is_err());

            let stale = prepare(&editor).respond(true).unwrap();
            let changed = prepare(&editor).respond(true).unwrap().apply(&mut editor, context).unwrap();
            assert_eq!(changed.revision, version.revision + 1);
            let newer = PageBreakContext { table: RepeatTitlesContext { version: changed, ..context.table }, ..context };
            assert!(matches!(stale.apply(&mut editor, newer), Err(AgentEditError::ChangedContext)));

            let after = TablePagination { page_break: TablePageBreak::Cell, ..before };
            let output = scratch.path().join(format!("copy.{extension}"));
            editor.save_new_file(changed, output.clone()).unwrap();
            let mut reader = open();
            let reopened = reader.open_file(output).unwrap();
            assert_eq!(reader.table_pagination(reopened, table).unwrap(), after);
            let undone = editor.undo(changed).unwrap();
            assert_eq!(editor.table_pagination(undone, table).unwrap(), before);
            assert!(editor.undo(undone).is_err());
            assert_eq!(std::fs::read(source).unwrap(), bytes);
            println!("{format:?}: Agent preflight, cancellation, stale approval, readback and one Undo");
        }
    }
}
