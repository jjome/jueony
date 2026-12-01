use jueony_editor_native::{CellParagraph, DocumentFormat, DocumentVersion, Jueony, TableAddress};

use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct JoinTablesContext {
    pub(crate) version: DocumentVersion,
    pub(crate) cell: CellParagraph,
    pub(crate) next: TableAddress,
    pub(crate) page: u32,
    pub(crate) format: DocumentFormat,
    pub(crate) tab: Option<u64>,
}

pub(crate) struct JoinTablesTarget {
    owner: SplitPrimaryTarget,
    context: JoinTablesContext,
}

pub(crate) struct JoinTablesReview(JoinTablesTarget);
pub(crate) struct ApprovedJoinTables(JoinTablesTarget);

impl JoinTablesTarget {
    pub(crate) fn capture(editor: &Jueony, context: JoinTablesContext) -> Result<Self, AgentEditError> {
        if !editor.can_join_table_with_next(context.version, context.cell.table, context.next) {
            return Err(AgentEditError::ProtectedRange);
        }
        let owner = SplitPrimaryTarget::seal(editor, context.version, context.page, context.cell, context.format)?;
        Ok(Self { owner, context })
    }

    pub(crate) fn verify(&self, editor: &Jueony, context: JoinTablesContext) -> Result<(), AgentEditError> {
        if context != self.context {
            return Err(AgentEditError::ChangedContext);
        }
        self.owner.verify(editor, context.version, context.page, Some(context.cell), context.format)?;
        if !editor.can_join_table_with_next(context.version, context.cell.table, context.next) {
            return Err(AgentEditError::ProtectedRange);
        }
        Ok(())
    }

    pub(crate) fn propose(self, editor: &Jueony, context: JoinTablesContext) -> Result<(JoinTablesReview, AgentReviewText), AgentEditError> {
        self.verify(editor, context)?;
        let front = context.cell.table;
        preflight_document(editor, context.version, context.format,
            |copy, version| copy.join_table_with_next(version, front, context.next).map_err(document_error),
            |copy, version, path| copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave),
            verify_copy,
        )?;
        // The join port accepts two 1×2 tables and verifies one 2×2 result.
        let written = join_text(&context);
        Ok((JoinTablesReview(self), AgentReviewText { before: written.before, after: written.after, changed: 1 }))
    }
}

/// Writes the approval text of joining the next table into the current one and places a unit
/// at the tables and at the removed separator paragraph.
fn join_text(context: &JoinTablesContext) -> crate::review_structure::BuiltReviewText {
    use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
    let front = context.cell.table.anchor;
    let (front_paragraph, rear) = (front.index + 1, context.next.anchor.index + 1);
    let location = format!("{}쪽 · 구역 {}", u64::from(context.page) + 1, front.section + 1);
    let (separate, joined) = (format!("문단 {front_paragraph}과 문단 {rear}: 1행 × 2열 표 2개"),
        format!("문단 {front_paragraph}: 2행 × 2열 표 1개"));
    let separator = format!("빈 구분 문단 {}", rear - 1);
    let mut text = ReviewTextBuilder::default();
    text.both(&location).both("\n")
        .unit(StructureUnit::replace(StructureKind::Table, &location, &separate, &joined))
        .sides(&separate, &joined)
        .sides("", "\n")
        .unit(StructureUnit::delete(StructureKind::Paragraph, &separator, "빈 문단"))
        .sides("", &format!("다음 표의 1행을 앞 표의 2행으로 옮기고 {separator}을 제거합니다."));
    text.finish()
}

impl JoinTablesReview {
    pub(crate) fn approve(self) -> ApprovedJoinTables { ApprovedJoinTables(self.0) }

    /// The two tables that join and the empty separator paragraph removed, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        join_text(&self.0.context).units
    }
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
            JoinTablesContext { version, next, page: 0, format: DocumentFormat::Hwpx, tab: None,
                cell: CellParagraph { table: front, row: 0, column: 0, paragraph: 0 } }
        };
        let context = prepare(&mut first);
        let foreign = prepare(&mut other);
        let sealed = JoinTablesTarget::capture(&first, context).unwrap();
        assert!(matches!(sealed.propose(&other, foreign), Err(AgentEditError::ChangedContext)));
    }

    #[test]
    fn a049_preflight_reopens_the_captured_format_and_rejects_another_tab() {
        let fixture = include_bytes!("../tests/fixtures/a048-exact-split.hwpx");
        let mut seed = open();
        let version = seed.open_document(fixture).unwrap();
        let anchor = Paragraph { section: 0, index: 0 };
        let front = seed.tables(version, anchor).unwrap()[0];
        let (split, next) = seed.split_table_at_row(version, front, 1).unwrap();
        for format in [DocumentFormat::Hwp, DocumentFormat::Hwpx] {
            let mut editor = open();
            let bytes = seed.encode_document(split, format).unwrap();
            let version = editor.open_document(&bytes).unwrap();
            let front = editor.tables(version, anchor).unwrap()[0];
            let next = editor.tables(version, next.anchor).unwrap()[0];
            let context = JoinTablesContext { version, next, page: 0, format, tab: Some(7),
                cell: CellParagraph { table: front, row: 0, column: 0, paragraph: 0 } };
            let target = JoinTablesTarget::capture(&editor, context).unwrap();
            assert!(matches!(target.verify(&editor, JoinTablesContext { tab: Some(8), ..context }),
                Err(AgentEditError::ChangedContext)));
            let (review, _) = target.propose(&editor, context).unwrap();
            assert!(matches!(review.approve().checked_target(&editor, JoinTablesContext { tab: Some(8), ..context }),
                Err(AgentEditError::ChangedContext)));
            assert_eq!(editor.page_layout(version, 0..1).unwrap().pages[0].tables.len(), 2);
        }
    }
}
