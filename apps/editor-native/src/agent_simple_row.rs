use jueony_editor_native::{DocumentVersion, Jueony};

use super::agent_cell_width::Selection;
use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowInsertion {
    BelowSelection,
    BeforeFirstRepeatedTableBodyRow,
    InsideVerticalMerge,
    BeforeFirstRepeatedTitleRow,
    BeforeLastRepeatedTitleRow,
    AfterLastRepeatedTitleRow,
}

impl RowInsertion {
    fn is_title(self) -> bool {
        matches!(self, Self::BeforeFirstRepeatedTitleRow | Self::BeforeLastRepeatedTitleRow | Self::AfterLastRepeatedTitleRow)
    }

    fn apply(
        self, editor: &mut Jueony, version: DocumentVersion,
        table: jueony_editor_native::TableAddress, row: u16,
    ) -> Result<DocumentVersion, AgentEditError> {
        let result = match self {
            Self::BelowSelection => match editor.insert_simple_table_row(version, table, row) {
                // A merged table is outside the simple port. Its verified grid edit keeps every span.
                Err(jueony_editor_native::DocumentError::Unsupported) => {
                    let edit = jueony_editor_native::MergedTableEdit::InsertRow { index: row };
                    return editor.edit_merged_table_grid(version, table, edit)
                        .map(|(version, _)| version).map_err(document_error);
                }
                result => result,
            },
            Self::BeforeFirstRepeatedTableBodyRow => editor.insert_repeated_first_body_row(version, table, row),
            Self::InsideVerticalMerge => editor.insert_table_row(version, table, row),
            Self::BeforeFirstRepeatedTitleRow => editor.insert_first_repeated_title_row(version, table),
            Self::BeforeLastRepeatedTitleRow => editor.insert_before_last_repeated_title_row(version, table, row),
            Self::AfterLastRepeatedTitleRow => editor.insert_last_repeated_title_row(version, table),
        };
        result.map(|receipt| receipt.version).map_err(document_error)
    }
}

/// Whether the selected table shows at least one merged cell on the selected page.
pub(super) fn table_has_merged_cells(editor: &Jueony, selection: Selection) -> Result<bool, AgentEditError> {
    let Selection { version, page, cell, .. } = selection;
    let end = page.checked_add(1).ok_or(AgentEditError::InvalidRange)?;
    let layout = editor.page_layout(version, page..end).map_err(document_error)?;
    Ok(layout.pages.first().is_some_and(|shown| shown.merged_cells.iter().any(|region| region.table == cell.table)))
}

pub(crate) struct SimpleRowReview {
    insertion: RowInsertion,
    owner: SplitPrimaryTarget,
    row: u16,
    /// The structure list rows, recorded while the selected cell and table layout are known.
    units: Vec<crate::review_structure::StructureUnit>,
}

impl SimpleRowReview {
    pub(crate) fn inserts_inside_vertical_merge(&self) -> bool {
        self.insertion == RowInsertion::InsideVerticalMerge
    }

    pub(crate) fn inserts_repeated_title(&self) -> bool {
        self.insertion.is_title()
    }

    pub(crate) fn inserts_trailing_title(&self) -> bool {
        self.insertion == RowInsertion::AfterLastRepeatedTitleRow
    }

    pub(crate) fn inserts_before_last_title(&self) -> bool {
        self.insertion == RowInsertion::BeforeLastRepeatedTitleRow
    }

    pub(crate) fn prepare(editor: &Jueony, selection: Selection, insertion: RowInsertion) -> Result<(Self, AgentReviewText), AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        let heading_rows = if insertion.is_title() {
            editor.table_pagination(version, cell.table).map_err(document_error)?.header_rows
        } else { 0 };
        let selected_last_title = heading_rows >= 2 && cell.row == heading_rows - 1;
        let insertion = if insertion == RowInsertion::AfterLastRepeatedTitleRow && selected_last_title {
            RowInsertion::BeforeLastRepeatedTitleRow
        } else { insertion };
        let row = match insertion {
            RowInsertion::BelowSelection => cell.row.checked_add(1).ok_or(AgentEditError::InvalidRange)?,
            RowInsertion::BeforeFirstRepeatedTableBodyRow | RowInsertion::InsideVerticalMerge => cell.row,
            RowInsertion::BeforeFirstRepeatedTitleRow => {
                if page != 0 || cell.row != 0 || cell.column >= 2 || cell.paragraph != 0 {
                    return Err(AgentEditError::ProtectedRange);
                }
                0
            }
            RowInsertion::BeforeLastRepeatedTitleRow | RowInsertion::AfterLastRepeatedTitleRow => {
                let options = editor.table_pagination(version, cell.table).map_err(document_error)?;
                let matches_boundary = match insertion {
                    RowInsertion::BeforeLastRepeatedTitleRow => selected_last_title,
                    _ => heading_rows > 0 && cell.row == heading_rows,
                };
                if page != 0 || cell.paragraph != 0 || !options.repeat_header
                    || !matches_boundary
                {
                    return Err(AgentEditError::ProtectedRange);
                }
                cell.row
            }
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
        let mut title_height = None;
        let mut body_rows = None;
        preflight_document(editor, version, format, |copy, version| {
            insertion.apply(copy, version, cell.table, row)
        }, |copy, version, path| {
            if insertion.is_title() {
                if !copy.table_pagination(version, cell.table).is_ok_and(|option| option.repeat_header && option.header_rows == heading_rows + 1) {
                    return Err(AgentEditError::PreflightReadback);
                }
                let layout = copy.page_layout(version, 0..1).map_err(document_error)?;
                let [shown] = layout.pages.as_slice() else { return Err(AgentEditError::PreflightReadback) };
                let height = shown.table_cells.iter().find(|part| (part.table, part.row, part.column) == (cell.table, row, 0))
                    .ok_or(AgentEditError::PreflightReadback)?.bounds.height;
                title_height = Some((height * 75.0).round() as u32);
                let first_page_last = shown.table_cells.iter().filter(|part| part.table == cell.table)
                    .map(|part| part.row).max().ok_or(AgentEditError::PreflightReadback)?;
                let last = if layout.total_pages == 2 {
                    let continuation = copy.page_layout(version, 1..2).map_err(document_error)?;
                    let [second] = continuation.pages.as_slice() else { return Err(AgentEditError::PreflightReadback) };
                    second.table_cells.iter().filter(|part| part.table == cell.table)
                        .map(|part| part.row).max().filter(|row| *row > first_page_last)
                        .ok_or(AgentEditError::PreflightReadback)?
                } else { first_page_last };
                body_rows = last.checked_sub(heading_rows);
            }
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
        }, |before, version, after, reopened| {
            verify_copy(before, version, after, reopened)?;
            if insertion.is_title()
                && before.table_pagination(version, cell.table).map_err(document_error)?
                    != after.table_pagination(reopened, cell.table).map_err(document_error)?
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        })?;
        let mut review = AgentReviewText {
            before: format!("{}쪽 · {}행 {}열", u64::from(page) + 1, u32::from(cell.row) + 1, u32::from(cell.column) + 1),
            after: match insertion {
                RowInsertion::BelowSelection => format!("선택 행 바로 아래에 빈 행 하나 삽입 ({}행)", u32::from(row) + 1),
                RowInsertion::BeforeFirstRepeatedTableBodyRow => format!("반복 제목을 유지하고 첫 본문 행 앞에 빈 행 하나 삽입 ({}행)", u32::from(row) + 1),
                RowInsertion::InsideVerticalMerge => "두 행 사이에 빈 행을 삽입하고 왼쪽 병합을 한 행 늘림".into(),
                RowInsertion::BeforeFirstRepeatedTitleRow | RowInsertion::BeforeLastRepeatedTitleRow | RowInsertion::AfterLastRepeatedTitleRow => {
                    let location = match insertion {
                        RowInsertion::AfterLastRepeatedTitleRow => "마지막 제목과 첫 본문 사이에",
                        RowInsertion::BeforeLastRepeatedTitleRow => "마지막 제목 행 바로 앞에",
                        _ => "맨 위에",
                    };
                    let height = title_height.ok_or(AgentEditError::PreflightReadback)?;
                    format!("{location} 빈 제목 행 삽입 · {height} HWPUNIT · 반복 제목 {}행\r\n기존 제목과 본문 보존 · 원본 파일 유지", heading_rows + 1)
                }
            },
            changed: 1,
        };
        if insertion == RowInsertion::BelowSelection && table_has_merged_cells(editor, selection)? {
            review.after.push_str("\r\n병합 셀 구조 유지 · 삽입 위치를 지나는 세로 병합은 한 행 늘어남");
        }
        if insertion.is_title() {
            let body_rows = body_rows.filter(|count| *count > 0).ok_or(AgentEditError::PreflightReadback)?;
            review.before.push_str(&format!("\r\n반복 제목 {heading_rows}행 · 본문 {body_rows}행"));
        }
        if let Some(height) = vertical {
            let (merged, added) = proposed_heights.ok_or(AgentEditError::PreflightReadback)?;
            review.before.push_str(&format!("\r\n왼쪽 열 1–2행 병합 · {height} HWPUNIT"));
            review.after.push_str(&format!("\r\n왼쪽 열 1–3행 병합 · {merged} HWPUNIT · 추가 행 {added} HWPUNIT"));
        }
        let units = {
            use crate::review_structure::{StructureKind, StructureUnit};
            let location = format!("{}쪽 · {}행 {}열", u64::from(page) + 1, u32::from(cell.row) + 1, u32::from(cell.column) + 1);
            let mut units = vec![StructureUnit::insert(StructureKind::Table, &location,
                review.after.lines().next().unwrap_or_default())];
            if insertion.is_title() {
                units.push(StructureUnit::replace(StructureKind::Table, &location,
                    &format!("반복 제목 {heading_rows}행"), &format!("반복 제목 {}행", heading_rows + 1)));
            }
            if let (Some(height), Some((merged, _))) = (vertical, proposed_heights) {
                units.push(StructureUnit::replace(StructureKind::Table, "왼쪽 열",
                    &format!("1–2행 병합 · {height} HWPUNIT"), &format!("1–3행 병합 · {merged} HWPUNIT")));
            }
            units
        };
        Ok((Self { owner, row, insertion, units }, review))
    }

    /// The inserted row and the title or merge it extends, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.units.clone()
    }

    pub(crate) fn apply_approved(self, editor: &mut Jueony, selection: Selection) -> Result<DocumentVersion, AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        self.owner.verify(editor, version, page, Some(cell), format)?;
        self.owner.verify_writable_source()?;
        self.insertion.apply(editor, version, cell.table, self.row)
    }
}
