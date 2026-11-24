use jueony_editor_native::{CellParagraph, DocumentFormat, DocumentVersion, Jueony, TableAddress};

use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct JoinTablesContext {
    pub(crate) version: DocumentVersion,
    pub(crate) cell: CellParagraph,
    pub(crate) next: TableAddress,
    pub(crate) page: u32,
}

pub(crate) struct JoinTablesTarget {
    owner: SplitPrimaryTarget,
    context: JoinTablesContext,
}

pub(crate) struct JoinTablesReview(JoinTablesTarget);
pub(crate) struct ApprovedJoinTables(JoinTablesTarget);

impl JoinTablesTarget {
    pub(crate) fn capture(editor: &Jueony, context: JoinTablesContext) -> Result<Self, AgentEditError> {
        let owner = SplitPrimaryTarget::seal(editor, context.version, context.page, context.cell, DocumentFormat::Hwpx)?;
        Ok(Self { owner, context })
    }

    fn verify(&self, editor: &Jueony, context: JoinTablesContext) -> Result<(), AgentEditError> {
        if context != self.context {
            return Err(AgentEditError::ChangedContext);
        }
        self.owner.verify(editor, context.version, context.page, Some(context.cell), DocumentFormat::Hwpx)
    }

    pub(crate) fn propose(self, editor: &Jueony, context: JoinTablesContext) -> Result<(JoinTablesReview, AgentReviewText), AgentEditError> {
        self.verify(editor, context)?;
        let front = context.cell.table;
        preflight_document(editor, context.version, DocumentFormat::Hwpx,
            |copy, version| copy.join_table_with_next(version, front, context.next).map_err(document_error),
            |copy, version, path| copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            verify_copy,
        )?;
        let rear = context.next.anchor.index + 1;
        let text = AgentReviewText {
            before: format!("{}쪽 · 문단 {}의 표와 문단 {rear}의 다음 표", u64::from(context.page) + 1, rear - 2),
            after: format!("다음 표의 행을 앞 표에 붙이고 빈 구분 문단 {}을 제거합니다.", rear - 1),
            changed: 1,
        };
        Ok((JoinTablesReview(self), text))
    }
}

impl JoinTablesReview {
    pub(crate) fn approve(self) -> ApprovedJoinTables { ApprovedJoinTables(self.0) }
}

impl ApprovedJoinTables {
    pub(crate) fn checked_target(self, editor: &Jueony, context: JoinTablesContext) -> Result<(), AgentEditError> {
        self.0.verify(editor, context)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{Paragraph, open};

    #[test]
    fn a049_seal_rejects_another_editor_with_identical_bytes() {
        let fixture = include_bytes!("../tests/fixtures/a048-exact-split.hwpx");
        let mut first = open();
        let mut other = open();
        let prepare = |editor: &mut Jueony| {
            let opened = editor.open_document(fixture).unwrap();
            let front = editor.tables(opened, Paragraph { section: 0, index: 0 }).unwrap()[0];
            let (version, next) = editor.split_table_at_row(opened, front, 1).unwrap();
            JoinTablesContext { version, next, page: 0,
                cell: CellParagraph { table: front, row: 0, column: 0, paragraph: 0 } }
        };
        let context = prepare(&mut first);
        let foreign = prepare(&mut other);
        let sealed = JoinTablesTarget::capture(&first, context).unwrap();
        assert!(matches!(sealed.propose(&other, foreign), Err(AgentEditError::ChangedContext)));
    }
}
