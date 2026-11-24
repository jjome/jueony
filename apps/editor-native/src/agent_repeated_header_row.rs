use jueony_editor_native::{
    CellParagraph, DocumentFormat, DocumentVersion, FileError, Jueony, TablePageBreak, TableRowReceipt,
};

use super::{AgentEditError, AgentReviewText, SplitPrimaryTarget, document_error, preflight_document, verify_copy};

pub(crate) struct InsertFirstBodyRowTarget {
    owner: SplitPrimaryTarget,
    format: DocumentFormat,
}

pub(crate) struct InsertFirstBodyRowCall {
    pub(crate) slot: usize,
}

pub(crate) struct InsertFirstBodyRowReview(InsertFirstBodyRowTarget);
pub(crate) struct ApprovedInsertFirstBodyRow(InsertFirstBodyRowTarget);

impl InsertFirstBodyRowTarget {
    pub(crate) fn capture(
        editor: &Jueony, version: DocumentVersion, page: u32, cell: CellParagraph, format: DocumentFormat,
    ) -> Result<Self, AgentEditError> {
        let owner = capture_first_body_row(editor, version, page, cell, format, |copy, version| {
            copy.insert_table_row(version, cell.table, cell.row).map(|receipt| receipt.version)
        })?;
        Ok(Self { owner, format })
    }

    pub(crate) fn propose(
        self, editor: &Jueony, version: DocumentVersion, page: u32, cell: CellParagraph,
        calls: &[InsertFirstBodyRowCall],
    ) -> Result<(InsertFirstBodyRowReview, AgentReviewText), AgentEditError> {
        if !matches!(calls, [InsertFirstBodyRowCall { slot: 0 }]) {
            return Err(AgentEditError::InvalidBatch);
        }
        self.owner.verify(editor, version, page, Some(cell), self.format)?;
        let text = AgentReviewText {
            before: format!("{}쪽 · 반복 제목 다음 {}행", u64::from(page) + 1, u32::from(cell.row) + 1),
            after: "첫 본문 행 앞에 빈 본문 행 하나를 삽입합니다.".into(),
            changed: 1,
        };
        Ok((InsertFirstBodyRowReview(self), text))
    }
}

fn capture_first_body_row(
    editor: &Jueony, version: DocumentVersion, page: u32, cell: CellParagraph, format: DocumentFormat,
    edit: impl FnOnce(&mut Jueony, DocumentVersion) -> Result<DocumentVersion, jueony_editor_native::DocumentError>,
) -> Result<SplitPrimaryTarget, AgentEditError> {
    match editor.view_source(version) {
        Ok((path, _)) => {
            let extension = match format { DocumentFormat::Hwp => "hwp", DocumentFormat::Hwpx => "hwpx" };
            if !path.extension().and_then(|part| part.to_str()).is_some_and(|part| part.eq_ignore_ascii_case(extension)) {
                return Err(AgentEditError::ChangedContext);
            }
        }
        Err(FileError::NoFileBinding) => {}
        Err(FileError::ExternalChange | FileError::NotFound) => return Err(AgentEditError::SourceChanged),
        Err(_) => return Err(AgentEditError::SourceUnavailable),
    }
    let options = editor.table_pagination(version, cell.table).map_err(document_error)?;
    let layout = editor.page_layout(version, page..page.saturating_add(1)).map_err(document_error)?;
    if options.page_break != TablePageBreak::Row || !options.repeat_header
        || options.header_rows == 0 || cell.row != options.header_rows
        || layout.pages.first().is_none_or(|page| {
            !page.table_cells.iter().any(|region| region.table == cell.table
                && region.row == cell.row && region.column == cell.column)
                || page.merged_cells.iter().any(|region| region.table == cell.table)
        })
    {
        return Err(AgentEditError::ProtectedRange);
    }
    editor.cell_paragraph(version, cell).map_err(document_error)?;
    preflight_document(editor, version, format, |copy, version| {
        let edited = edit(copy, version).map_err(document_error)?;
        let result = copy.page_layout(edited, page..page.saturating_add(1)).map_err(document_error)?;
        if result.total_pages != layout.total_pages || result.pages.first().is_none_or(|page| {
            !page.table_cells.iter().any(|region| region.table == cell.table && region.row == cell.row)
        }) {
            return Err(AgentEditError::PreflightReadback);
        }
        Ok(edited)
    }, |copy, version, path| {
        copy.save_new_file(version, path).map(|_| ()).map_err(|_| AgentEditError::PreflightSave)
    }, |before, version, after, reopened| {
        verify_copy(before, version, after, reopened)?;
        if after.table_pagination(reopened, cell.table).map_err(document_error)? != options {
            return Err(AgentEditError::PreflightReadback);
        }
        Ok(())
    })?;
    SplitPrimaryTarget::seal(editor, version, page, cell, format)
}

impl InsertFirstBodyRowReview {
    pub(crate) fn approve(self) -> ApprovedInsertFirstBodyRow { ApprovedInsertFirstBodyRow(self.0) }
}

impl ApprovedInsertFirstBodyRow {
    pub(crate) fn apply(
        self, editor: &mut Jueony, version: DocumentVersion, page: u32, cell: CellParagraph,
        format: DocumentFormat,
    ) -> Result<TableRowReceipt, AgentEditError> {
        self.0.owner.verify(editor, version, page, Some(cell), format)?;
        editor.insert_table_row(version, cell.table, cell.row).map_err(document_error)
    }
}

pub(crate) struct DeleteFirstBodyRowTarget {
    owner: SplitPrimaryTarget,
    format: DocumentFormat,
}

pub(crate) struct DeleteFirstBodyRowCall {
    pub(crate) slot: usize,
}

pub(crate) struct DeleteFirstBodyRowReview(DeleteFirstBodyRowTarget);
pub(crate) struct ApprovedDeleteFirstBodyRow(DeleteFirstBodyRowTarget);

impl DeleteFirstBodyRowTarget {
    pub(crate) fn capture(
        editor: &Jueony, version: DocumentVersion, page: u32, cell: CellParagraph, format: DocumentFormat,
    ) -> Result<Self, AgentEditError> {
        let owner = capture_first_body_row(editor, version, page, cell, format, |copy, version| {
            copy.delete_table_strip(version, cell, true).map(|(version, _)| version)
        })?;
        Ok(Self { owner, format })
    }

    pub(crate) fn propose(
        self, editor: &Jueony, version: DocumentVersion, page: u32, cell: CellParagraph,
        calls: &[DeleteFirstBodyRowCall],
    ) -> Result<(DeleteFirstBodyRowReview, AgentReviewText), AgentEditError> {
        if !matches!(calls, [DeleteFirstBodyRowCall { slot: 0 }]) {
            return Err(AgentEditError::InvalidBatch);
        }
        self.owner.verify(editor, version, page, Some(cell), self.format)?;
        let text = AgentReviewText {
            before: format!("{}쪽 · 반복 제목 다음 {}행", u64::from(page) + 1, u32::from(cell.row) + 1),
            after: "첫 본문 행의 모든 셀을 삭제합니다.".into(),
            changed: 1,
        };
        Ok((DeleteFirstBodyRowReview(self), text))
    }
}

impl DeleteFirstBodyRowReview {
    pub(crate) fn approve(self) -> ApprovedDeleteFirstBodyRow { ApprovedDeleteFirstBodyRow(self.0) }
}

impl ApprovedDeleteFirstBodyRow {
    pub(crate) fn apply(
        self, editor: &mut Jueony, version: DocumentVersion, page: u32, cell: CellParagraph,
        format: DocumentFormat,
    ) -> Result<(DocumentVersion, jueony_editor_native::TableDimensions), AgentEditError> {
        self.0.owner.verify(editor, version, page, Some(cell), format)?;
        editor.delete_table_strip(version, cell, true).map_err(document_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jueony_editor_native::{open, PageLength, Paragraph, ReplaceCellText, CellTextRange, TableAddress, TablePagination, TextPosition};

    fn sample(format: DocumentFormat) -> (Vec<u8>, TableAddress) {
        let mut editor = open();
        let blank = editor.create_document().unwrap();
        let at = TextPosition { paragraph: Paragraph { section: 0, index: 0 }, byte: 0 };
        let created = editor.insert_table_with_width(blank, at, 4, 2, PageLength(12000)).unwrap();
        let table = created.table;
        let mut version = created.version;
        for (row, text) in ["제목 1", "제목 2", "본문🙂", "마지막"].into_iter().enumerate() {
            let paragraph = CellParagraph { table, row: row as u16, column: 0, paragraph: 0 };
            version = editor.replace_cell_text(ReplaceCellText {
                version, range: CellTextRange { paragraph, bytes: 0..0 }, replacement: text,
            }).unwrap().version;
        }
        let pagination = TablePagination { page_break: TablePageBreak::Row, header_rows: 2, repeat_header: true };
        let version = editor.set_table_pagination(version, table, pagination).unwrap();
        (editor.encode_document(version, format).unwrap(), table)
    }

    #[test]
    fn n007_approved_body_row_deletion_preserves_titles_and_history() {
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let (bytes, table) = sample(format);
            let scratch = tempfile::tempdir().unwrap();
            let input = scratch.path().join(format!("input.{extension}"));
            std::fs::write(&input, &bytes).unwrap();
            let mut editor = open();
            let version = editor.open_file(input.clone()).unwrap();
            let cell = |row| CellParagraph { table, row, column: 0, paragraph: 0 };
            let calls = [DeleteFirstBodyRowCall { slot: 0 }];
            let before = editor.page_layout(version, 0..1).unwrap();
            let headers = editor.table_pagination(version, table).unwrap();
            let capture = |editor: &Jueony| DeleteFirstBodyRowTarget::capture(editor, version, 0, cell(2), format).unwrap();
            let proposal = |editor: &Jueony| capture(editor).propose(editor, version, 0, cell(2), &calls).unwrap().0;
            assert!(matches!(DeleteFirstBodyRowTarget::capture(&editor, version, 0, cell(1), format),
                Err(AgentEditError::ProtectedRange)));
            assert!(matches!(capture(&editor).propose(&editor, version, 0, cell(2), &[]),
                Err(AgentEditError::InvalidBatch)));
            drop(proposal(&editor));
            assert!(matches!(proposal(&editor).approve().apply(&mut editor, version, 0, cell(3), format),
                Err(AgentEditError::ChangedContext)));
            assert_eq!(editor.page_layout(version, 0..1).unwrap(), before);
            assert!(editor.undo(version).is_err());
            let stale = proposal(&editor).approve();
            let (edited, dimensions) = proposal(&editor).approve().apply(&mut editor, version, 0, cell(2), format).unwrap();
            assert!(matches!(stale.apply(&mut editor, edited, 0, cell(2), format), Err(AgentEditError::ChangedContext)));
            assert_eq!((dimensions.rows, dimensions.columns), (3, 2));
            let after = editor.page_layout(edited, 0..1).unwrap();
            assert_eq!(after.pages[0].table_cells.iter().filter(|region| region.table == table).count(), 6);
            assert!(!after.pages[0].merged_cells.iter().any(|region| region.table == table));
            let undone = editor.undo(edited).unwrap();
            assert_eq!(editor.page_layout(undone, 0..1).unwrap(), before);
            assert!(editor.undo(undone).is_err());
            let redone = editor.redo(undone).unwrap();
            assert_eq!(editor.page_layout(redone, 0..1).unwrap(), after);
            let output = scratch.path().join(format!("copy.{extension}"));
            editor.save_new_file(redone, output.clone()).unwrap();
            let mut reopened = open();
            let current = reopened.open_file(output).unwrap();
            assert_eq!(reopened.table_pagination(current, table).unwrap(), headers);
            assert_eq!(reopened.page_layout(current, 0..1).unwrap(), after);
            for (row, expected) in ["제목 1", "제목 2", "마지막"].into_iter().enumerate() {
                assert_eq!(reopened.cell_paragraph(current, cell(row as u16)).unwrap(), expected);
            }
            assert!(std::fs::read(input).unwrap() == bytes);
            println!("{format:?}: approved first-body deletion, history, title flags and same-format readback");
        }
    }

    #[test]
    fn n007_approved_body_row_insertion_round_trips_with_one_undo_and_redo() {
        for (format, extension) in [(DocumentFormat::Hwp, "hwp"), (DocumentFormat::Hwpx, "hwpx")] {
            let (bytes, table) = sample(format);
            let scratch = tempfile::tempdir().unwrap();
            let input = scratch.path().join(format!("input.{extension}"));
            std::fs::write(&input, &bytes).unwrap();
            let mut editor = open();
            let version = editor.open_file(input.clone()).unwrap();
            let cell = |row| CellParagraph { table, row, column: 0, paragraph: 0 };
            let capture = |editor: &Jueony| InsertFirstBodyRowTarget::capture(editor, version, 0, cell(2), format);
            let calls = [InsertFirstBodyRowCall { slot: 0 }];
            let before = editor.page_layout(version, 0..1).unwrap();
            let other_format = match format { DocumentFormat::Hwp => DocumentFormat::Hwpx, DocumentFormat::Hwpx => DocumentFormat::Hwp };
            assert!(matches!(InsertFirstBodyRowTarget::capture(&editor, version, 0, cell(2), other_format),
                Err(AgentEditError::ChangedContext)));
            assert!(matches!(InsertFirstBodyRowTarget::capture(&editor, version, 0, cell(1), format),
                Err(AgentEditError::ProtectedRange)));
            assert!(matches!(capture(&editor).unwrap().propose(&editor, version, 0, cell(2), &[]),
                Err(AgentEditError::InvalidBatch)));
            let review = capture(&editor).unwrap().propose(&editor, version, 0, cell(2), &calls).unwrap().0;
            drop(review);
            let review = capture(&editor).unwrap().propose(&editor, version, 0, cell(2), &calls).unwrap().0;
            assert!(matches!(review.approve().apply(&mut editor, version, 0, cell(3), format),
                Err(AgentEditError::ChangedContext)));
            assert_eq!(editor.page_layout(version, 0..1).unwrap(), before);
            assert!(editor.undo(version).is_err());
            let stale = capture(&editor).unwrap().propose(&editor, version, 0, cell(2), &calls).unwrap().0.approve();
            let review = capture(&editor).unwrap().propose(&editor, version, 0, cell(2), &calls).unwrap().0;
            let receipt = review.approve().apply(&mut editor, version, 0, cell(2), format).unwrap();
            assert!(matches!(stale.apply(&mut editor, receipt.version, 0, cell(2), format),
                Err(AgentEditError::ChangedContext)));
            assert_eq!((receipt.inserted_row, receipt.dimensions.rows, receipt.dimensions.columns), (2, 5, 2));
            let after = editor.page_layout(receipt.version, 0..1).unwrap();
            assert_eq!(after.pages[0].table_cells.iter().filter(|region| region.table == table).count(), 10);
            assert!(!after.pages[0].merged_cells.iter().any(|region| region.table == table));
            let undone = editor.undo(receipt.version).unwrap();
            assert_eq!(editor.page_layout(undone, 0..1).unwrap(), before);
            assert!(editor.undo(undone).is_err());
            let redone = editor.redo(undone).unwrap();
            assert_eq!(editor.page_layout(redone, 0..1).unwrap(), after);
            let path = scratch.path().join(format!("copy.{extension}"));
            editor.save_new_file(redone, path.clone()).unwrap();
            let mut reopened = open();
            let current = reopened.open_file(path).unwrap();
            assert_eq!(reopened.table_pagination(current, table).unwrap(), editor.table_pagination(redone, table).unwrap());
            assert_eq!(reopened.page_layout(current, 0..1).unwrap(), after);
            for (row, expected) in ["제목 1", "제목 2", "", "본문🙂", "마지막"].into_iter().enumerate() {
                assert_eq!(reopened.cell_paragraph(current, cell(row as u16)).unwrap(), expected);
            }
            assert_eq!(std::fs::read(input).unwrap(), bytes);
            println!("{format:?}: approved first-body insertion, history, title flags and same-format readback");
        }
    }
}
