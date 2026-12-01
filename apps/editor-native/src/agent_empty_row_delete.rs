use jueony_editor_native::{CellParagraph, DocumentVersion, Jueony};

use super::agent_cell_width::Selection;
use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowDeletion {
    Empty,
    RepeatedBody,
    VerticalMerge,
    FirstTitle,
    LastTitle,
}

pub(crate) struct EmptyRowDeleteReview {
    owner: SplitPrimaryTarget,
    cell: CellParagraph,
    kind: RowDeletion,
    /// The structure list rows, recorded while the row, titles and merge heights are known.
    units: Vec<crate::review_structure::StructureUnit>,
}

impl EmptyRowDeleteReview {
    pub(crate) fn kind(&self) -> RowDeletion { self.kind }

    pub(crate) fn prepare(editor: &Jueony, selection: Selection, kind: RowDeletion) -> Result<(Self, AgentReviewText), AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        let row = cell.row;
        if kind == RowDeletion::FirstTitle && (page != 0 || row != 0 || cell.column >= 2 || cell.paragraph != 0) {
            return Err(AgentEditError::ProtectedRange);
        }
        let owner = SplitPrimaryTarget::seal(editor, version, page, cell, format)?;
        owner.verify_writable_source()?;
        let original_heights = if kind == RowDeletion::VerticalMerge {
            if (page, cell.row, cell.column, cell.paragraph) != (0, 1, 1, 0)
                || !editor.cell_paragraph(version, cell).map_err(document_error)?.is_empty()
            {
                return Err(AgentEditError::ProtectedRange);
            }
            Some(vertical_heights::<3>(editor, version, cell)?)
        } else { None };
        let title_options = if matches!(kind, RowDeletion::FirstTitle | RowDeletion::LastTitle) {
            let options = editor.table_pagination(version, cell.table).map_err(document_error)?;
            if page != 0 || cell.paragraph != 0 || !options.repeat_header
                || options.header_rows < 2
                || (kind == RowDeletion::LastTitle && row.checked_add(1) != Some(options.header_rows))
            {
                return Err(AgentEditError::ProtectedRange);
            }
            Some(options)
        } else { None };
        let mut proposed_heights = None;
        preflight_document(editor, version, format, |copy, version| {
            delete_row(copy, version, cell, kind)
        }, |copy, version, path| {
            if let Some(mut expected) = title_options {
                expected.header_rows -= 1;
                if copy.table_pagination(version, cell.table).map_err(document_error)? != expected {
                    return Err(AgentEditError::PreflightReadback);
                }
            }
            if original_heights.is_some() {
                proposed_heights = Some(vertical_heights::<2>(copy, version, cell)?);
            }
            copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
        }, |before, version, after, reopened| {
            verify_copy(before, version, after, reopened)?;
            if matches!(kind, RowDeletion::FirstTitle | RowDeletion::LastTitle)
                && before.table_pagination(version, cell.table).map_err(document_error)?
                    != after.table_pagination(reopened, cell.table).map_err(document_error)?
            {
                return Err(AgentEditError::PreflightReadback);
            }
            Ok(())
        })?;
        let mut before = format!("{}쪽 · {}행 {}열", u64::from(page) + 1, u32::from(row) + 1, u32::from(cell.column) + 1);
        let after = if kind == RowDeletion::RepeatedBody {
            for column in 0..2 {
                let value = editor.cell_paragraph(version, jueony_editor_native::CellParagraph { column, paragraph: 0, ..cell })
                    .map_err(document_error)?;
                before.push_str(&format!("\r\n{}열 [셀 값 시작]{}[셀 값 끝]", column + 1, value));
            }
            format!("반복 제목 유지 · 첫 본문 행 삭제 ({}행)", u32::from(row) + 1)
        } else if let Some((merged, [upper, blank, lower])) = original_heights {
            let (remaining_merge, [remaining_upper, remaining_lower]) = proposed_heights
                .ok_or(AgentEditError::PreflightReadback)?;
            before.push_str(&format!("\r\n2행 2열: 빈 셀 · 삭제 행 {blank} HWPUNIT\r\n왼쪽 1–3행 병합 {merged} HWPUNIT · 오른쪽 {upper}, {blank}, {lower} HWPUNIT"));
            format!("가운데 빈 행 삭제 · 왼쪽 1–2행 병합 {remaining_merge} HWPUNIT · 오른쪽 {remaining_upper}, {remaining_lower} HWPUNIT")
        } else if kind == RowDeletion::FirstTitle {
            let headings = title_options.ok_or(AgentEditError::PreflightReadback)?.header_rows;
            before.push_str(&format!("\r\n첫 제목 행 1·2열: 빈 셀 · 반복 제목 {headings}행"));
            format!("첫 빈 제목 행 삭제 · 기존 둘째 제목 행을 첫 제목 행으로 유지 · 반복 제목 {}행", headings - 1)
        } else if let Some(options) = title_options {
            before.push_str(&format!("\r\n마지막 제목 행: 빈 셀 · 반복 제목 {}행", options.header_rows));
            format!("마지막 빈 제목 행 삭제 · 앞 제목 행 유지 · 반복 제목 {}행", options.header_rows - 1)
        } else if super::agent_simple_row::table_has_merged_cells(editor, selection)? {
            format!("선택한 빈 행 삭제 ({}행)\r\n병합 셀 구조 유지 · 삭제 행을 지나는 세로 병합은 한 행 줄어듦", u32::from(row) + 1)
        } else {
            format!("선택한 빈 행 삭제 ({}행)", u32::from(row) + 1)
        };
        // The text describes one deleted row with its title count or merge, so its units start it.
        use crate::review_structure::{ReviewTextBuilder, StructureKind, StructureUnit};
        let location = format!("{}쪽 · {}행 {}열", u64::from(page) + 1, u32::from(row) + 1, u32::from(cell.column) + 1);
        let label = match kind {
            RowDeletion::FirstTitle => "첫 빈 제목 행",
            RowDeletion::LastTitle => "마지막 빈 제목 행",
            RowDeletion::RepeatedBody => "첫 본문 행",
            RowDeletion::VerticalMerge => "가운데 빈 행",
            RowDeletion::Empty => "빈 행",
        };
        let mut text = ReviewTextBuilder::default();
        text.unit(StructureUnit::delete(StructureKind::Table, &location, &format!("{label} ({}행)", u32::from(row) + 1)));
        if let Some(options) = title_options {
            text.unit(StructureUnit::replace(StructureKind::Table, &location,
                &format!("반복 제목 {}행", options.header_rows), &format!("반복 제목 {}행", options.header_rows - 1)));
        }
        if let (Some((merged, _)), Some((remaining, _))) = (original_heights, proposed_heights) {
            text.unit(StructureUnit::replace(StructureKind::Table, &format!("{location} · 왼쪽 병합"),
                &format!("1–3행 {merged} HWPUNIT"), &format!("1–2행 {remaining} HWPUNIT")));
        }
        text.sides(&before, &after);
        let text = text.finish();
        let review = AgentReviewText { before: text.before, after: text.after, changed: 1 };
        Ok((Self { owner, cell, kind, units: text.units }, review))
    }

    /// The deleted row and the title count or merge it shortens, for the structure list.
    pub(crate) fn structure_units(&self) -> Vec<crate::review_structure::StructureUnit> {
        self.units.clone()
    }

    pub(crate) fn apply_approved(self, editor: &mut Jueony, selection: Selection) -> Result<DocumentVersion, AgentEditError> {
        let Selection { version, page, cell, format } = selection;
        self.owner.verify(editor, version, page, Some(cell), format)?;
        self.owner.verify_writable_source()?;
        delete_row(editor, version, self.cell, self.kind)
    }
}

fn delete_row(
    editor: &mut Jueony, version: DocumentVersion, cell: CellParagraph, kind: RowDeletion,
) -> Result<DocumentVersion, AgentEditError> {
    let result = match kind {
        RowDeletion::Empty => match editor.delete_empty_table_row(version, cell.table, cell.row) {
            // A merged table is outside the simple port. Its verified grid edit keeps every span.
            Err(jueony_editor_native::DocumentError::Unsupported) => editor.edit_merged_table_grid(
                version, cell.table,
                jueony_editor_native::MergedTableEdit::DeleteRow { row: cell.row, empty_only: true },
            ),
            result => result,
        },
        RowDeletion::RepeatedBody => editor.delete_repeated_first_body_row(version, cell.table, cell.row),
        RowDeletion::VerticalMerge => editor.delete_table_strip(version, cell, true),
        RowDeletion::FirstTitle => editor.delete_empty_first_title_row(version, cell.table, cell.row),
        RowDeletion::LastTitle => editor.delete_empty_last_title_row(version, cell.table, cell.row),
    };
    result.map(|(version, _)| version).map_err(document_error)
}

#[cfg(all(test, windows))]
#[test]
#[ignore = "requires HWP/HWPX synthetic fixtures generated by the N007 wrapper target"]
fn n007_two_page_last_title_approval_seals_and_undoes_in_both_formats() {
    use jueony_editor_native::{DocumentFormat, open};
    let directory = std::path::PathBuf::from(std::env::var_os("JUEONY_N007_TWO_PAGE_FIXTURES").unwrap());
    let scratch = tempfile::tempdir().unwrap();
    for (format, ext) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
        let mut editor = open();
        for case in ["occupied", "blank"] {
            let bytes = std::fs::read(directory.join(format!("{case}.{ext}"))).unwrap();
            let input = scratch.path().join(format!("{case}.{ext}"));
            std::fs::write(&input, &bytes).unwrap();
            let version = editor.open_file(input.clone()).unwrap();
            let before = editor.page_layout(version, 0..2).unwrap();
            assert_eq!(before.total_pages, 2);
            let table = before.pages[0].table_cells[0].table;
            let cell = CellParagraph { table, row: 1, column: 0, paragraph: 0 };
            let selection = Selection { version, page: 0, cell, format };
            let prepare = |editor: &Jueony| EmptyRowDeleteReview::prepare(editor, selection, RowDeletion::LastTitle);
            if case == "occupied" {
                assert!(!editor.cell_paragraph(version, cell).unwrap().is_empty());
                assert!(prepare(&editor).is_err());
                assert!(editor.undo(version).is_err());
            } else {
                let (cancelled, comparison) = prepare(&editor).unwrap();
                assert!(comparison.before.contains("반복 제목 2행") && comparison.after.contains("반복 제목 1행"));
                drop(cancelled);
                let (stale, _) = prepare(&editor).unwrap();
                assert!(stale.apply_approved(&mut editor, Selection { page: 1, ..selection }).is_err());
                assert_eq!(editor.page_layout(version, 0..2).unwrap(), before);
                assert!(editor.undo(version).is_err());
                let (approved, _) = prepare(&editor).unwrap();
                let edited = approved.apply_approved(&mut editor, selection).unwrap();
                assert_eq!(edited.revision, version.revision + 1);
                let after = editor.page_layout(edited, 0..2).unwrap();
                let output = scratch.path().join(format!("approved.{ext}"));
                editor.save_new_file(edited, output.clone()).unwrap();
                let undone = editor.undo(edited).unwrap();
                assert_eq!(editor.page_layout(undone, 0..2).unwrap(), before);
                assert!(editor.undo(undone).is_err());
                let redone = editor.redo(undone).unwrap();
                assert_eq!(editor.page_layout(redone, 0..2).unwrap(), after);
                assert!(editor.redo(redone).is_err());
                let saved = editor.open_file(output).unwrap();
                assert_eq!(editor.page_layout(saved, 0..2).unwrap(), after);
                assert_eq!(editor.table_pagination(saved, table).unwrap().header_rows, 1);
            }
            assert_eq!(std::fs::read(input).unwrap(), bytes);
        }
    }
}

fn vertical_heights<const ROWS: usize>(
    editor: &Jueony, version: DocumentVersion, cell: CellParagraph,
) -> Result<(u32, [u32; ROWS]), AgentEditError> {
    let layout = editor.page_layout(version, 0..1).map_err(document_error)?;
    let [page] = layout.pages.as_slice() else { return Err(AgentEditError::ProtectedRange) };
    let [merged] = page.merged_cells.as_slice() else { return Err(AgentEditError::ProtectedRange) };
    if layout.total_pages != 1 || page.tables.len() != 1 || page.table_cells.len() != ROWS
        || (merged.table, merged.row, merged.column) != (cell.table, 0, 0)
    {
        return Err(AgentEditError::ProtectedRange);
    }
    let units = |height: f64| (height * 75.0).round() as u32;
    let mut heights = [0; ROWS];
    for (row, height) in heights.iter_mut().enumerate() {
        let part = page.table_cells.iter().find(|part| (part.table, usize::from(part.row), part.column) == (cell.table, row, 1))
            .ok_or(AgentEditError::ProtectedRange)?;
        *height = units(part.bounds.height);
    }
    Ok((units(merged.bounds.height), heights))
}
