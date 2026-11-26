use jueony_editor_native::{DocumentVersion, Jueony};

use super::agent_cell_width::Selection;
use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowInsertion {
    BelowSelection,
    BeforeFirstRepeatedTableBodyRow,
    InsideVerticalMerge,
}

impl RowInsertion {
    fn apply(
        self, editor: &mut Jueony, version: DocumentVersion,
        table: jueony_editor_native::TableAddress, row: u16,
    ) -> Result<DocumentVersion, AgentEditError> {
        let result = match self {
            Self::BelowSelection => editor.insert_simple_table_row(version, table, row),
            Self::BeforeFirstRepeatedTableBodyRow => editor.insert_repeated_first_body_row(version, table, row),
            Self::InsideVerticalMerge => editor.insert_table_row(version, table, row),
        };
        result.map(|receipt| receipt.version).map_err(document_error)
    }
}

pub(crate) struct SimpleRowReview {
    insertion: RowInsertion,
    owner: SplitPrimaryTarget,
    row: u16,
}

impl SimpleRowReview {
    pub(crate) fn inserts_inside_vertical_merge(&self) -> bool {
        self.insertion == RowInsertion::InsideVerticalMerge
    }

    pub(crate) fn prepare(editor: &Jueony, selection: Selection, insertion: RowInsertion) -> Result<(Self, AgentReviewText), AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        let row = match insertion {
            RowInsertion::BelowSelection => cell.row.checked_add(1).ok_or(AgentEditError::InvalidRange)?,
            RowInsertion::BeforeFirstRepeatedTableBodyRow | RowInsertion::InsideVerticalMerge => cell.row,
        };
        let vertical = if insertion == RowInsertion::InsideVerticalMerge {
            let layout = editor.page_layout(version, 0..1).map_err(document_error)?;
            let [shown] = layout.pages.as_slice() else { return Err(AgentEditError::ProtectedRange) };
            let [merged] = shown.merged_cells.as_slice() else { return Err(AgentEditError::ProtectedRange) };
            if (page, cell.row, cell.column, cell.paragraph) != (0, 1, 1, 0)
                || layout.total_pages != 1 || shown.tables.len() != 1
                || (merged.table, merged.row, merged.column) != (cell.table, 0, 0)
                || shown.table_cells.len() != 2
            {
                return Err(AgentEditError::ProtectedRange);
            }
            Some((merged.bounds.height * 75.0).round() as u32)
        } else {
            None
        };
        let owner = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        owner.verify_writable_source()?;
        let mut proposed_heights = None;
        preflight_document(editor, version, format, |copy, version| {
            insertion.apply(copy, version, cell.table, row)
        }, |copy, version, path| {
            if vertical.is_some() {
                let layout = copy.page_layout(version, 0..1).map_err(document_error)?;
                let [shown] = layout.pages.as_slice() else { return Err(AgentEditError::PreflightReadback) };
                let [merged] = shown.merged_cells.as_slice() else { return Err(AgentEditError::PreflightReadback) };
                if layout.total_pages != 1 || shown.tables.len() != 1
                    || (merged.table, merged.row, merged.column) != (cell.table, 0, 0)
                    || shown.table_cells.len() != 3
                    || !(0..3).all(|row| shown.table_cells.iter()
                        .any(|part| (part.table, part.row, part.column) == (cell.table, row, 1)))
                {
                    return Err(AgentEditError::PreflightReadback);
                }
                let added = shown.table_cells.iter()
                    .find(|part| part.row == row).ok_or(AgentEditError::PreflightReadback)?;
                proposed_heights = Some(((merged.bounds.height * 75.0).round() as u32,
                    (added.bounds.height * 75.0).round() as u32));
            }
            copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, verify_copy)?;
        let mut review = AgentReviewText {
            before: format!("{}쪽 · {}행 {}열", u64::from(page) + 1, u32::from(cell.row) + 1, u32::from(cell.column) + 1),
            after: match insertion {
                RowInsertion::BelowSelection => format!("선택 행 바로 아래에 빈 행 하나 삽입 ({}행)", u32::from(row) + 1),
                RowInsertion::BeforeFirstRepeatedTableBodyRow => format!("반복 제목을 유지하고 첫 본문 행 앞에 빈 행 하나 삽입 ({}행)", u32::from(row) + 1),
                RowInsertion::InsideVerticalMerge => "두 행 사이에 빈 행을 삽입하고 왼쪽 병합을 한 행 늘림".into(),
            },
            changed: 1,
        };
        if let Some(height) = vertical {
            let (merged, added) = proposed_heights.ok_or(AgentEditError::PreflightReadback)?;
            review.before.push_str(&format!("\r\n왼쪽 열 1–2행 병합 · {height} HWPUNIT"));
            review.after.push_str(&format!("\r\n왼쪽 열 1–3행 병합 · {merged} HWPUNIT · 추가 행 {added} HWPUNIT"));
        }
        Ok((Self { owner, row, insertion }, review))
    }

    pub(crate) fn apply_approved(self, editor: &mut Jueony, selection: Selection) -> Result<DocumentVersion, AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        self.owner.verify(editor, version, page, Some(cell), format)?;
        self.owner.verify_writable_source()?;
        self.insertion.apply(editor, version, cell.table, self.row)
    }
}
